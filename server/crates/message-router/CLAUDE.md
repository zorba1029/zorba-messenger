# server/crates/message-router/ — Message Routing & Persistence

## Current Status: 100% — Phase 4 + Block Enforcement + Delta Sync + Metadata Update
- Kafka consumer reads from `messages.inbound`, persists to ScyllaDB — works
- Recipient resolution queries `conversation_members` table and routes to each member
- **SEND**: validates conversation + membership, assigns sequence, encrypts, persists, updates conversation metadata (last_message_at, last_sequence, user_conversations), routes
- **DELIVERY_ACK**: routed back to original sender for ✓✓ UI
- **READ_RECEIPT**: updates `last_read_seq` in ScyllaDB, routes to original sender for blue check
- **EDIT**: validates sender ownership + 48h window, re-encrypts, updates edit_version, broadcasts
- **DELETE**: delete-for-everyone (soft delete, broadcast) or delete-for-me (add to deleted_for set)
- **REACTION**: add/remove emoji reactions via read-modify-write on MAP<TEXT, FROZEN<SET<UUID>>>, broadcasts
- **CALL_SIGNAL**: relays call signaling events (offer, answer, ICE candidate, hangup) to target user — ephemeral, no persistence
- **SYNC_REQUEST**: delta sync — queries messages after last_seq per conversation, decrypts, routes back to requester
- Binary crate (has `main.rs`) — Kafka consumer only, no HTTP port

### What Exists
- `main.rs`: Kafka consumer loop setup
- `router.rs`: Message dispatching — SEND, ACK, DELIVERY_ACK, READ_RECEIPT, EDIT, DELETE, REACTION, CALL_SIGNAL, SYNC_REQUEST. Block enforcement: SEND handler checks Redis SISMEMBER blocked_by:{recipient} sender_id before routing, silently skips delivery to users who blocked the sender
- `persistence.rs`: ScyllaDB writes + queries (persist, get_members, validate, update_last_read_seq, get_sequence_by_message_id, get_message_sender, get_message_timestamp, update_message_content, soft_delete, delete_for_user, add/remove_reaction)
- `routing.rs`: Kafka produce to `messages.outbound.{server_id}` per recipient
- `sequence.rs`: Atomic sequence number assignment via Redis INCR
- `schema/messages.cql`: ScyllaDB DDL (legacy copy, canonical at `server/migrations/scylla/`)

## Purpose
Central message processing service. Consumes from Kafka, persists to ScyllaDB, routes to recipients, manages offline queue.

## Responsibilities
- Consume `messages.inbound` from Kafka
- Assign `sequence_num` per conversation (atomic counter in Redis)
- Persist message to ScyllaDB `messages_by_conversation`
- Server-side encrypt message content before storage (AES-256-GCM)
- Route to recipient:
  - Online → publish to `messages.outbound.{server_id}` (lookup via Redis)
  - Offline → write to `offline_queue` table + trigger push notification
- Process EDIT, DELETE, REACTION events (update ScyllaDB)
- Handle ephemeral messages (set TTL)
- Process SYNC_REQUEST → batch read from offline_queue → SYNC_RESPONSE

## Message Flow (SEND)
```
1. Kafka consumer receives Envelope from messages.inbound
2. Validate: sender exists, conversation exists, sender is member
3. Assign sequence_num: INCR conversation:{conv_id}:seq in Redis
4. Encrypt payload: AES-256-GCM(message_content, server_key)
5. Persist to ScyllaDB: messages_by_conversation
6. For each recipient:
   a. Lookup presence in Redis → get server_id
   b. If online: Kafka produce → messages.outbound.{server_id}
   c. If offline: Insert to offline_queue + enqueue push notification
7. Send ACK back to sender (via their connection server)
```

## ScyllaDB Tables

### messages_by_conversation (primary message store)
```sql
CREATE TABLE messages_by_conversation (
    conversation_id UUID,    -- UUIDv7, partition key
    sequence_num    BIGINT,  -- server-assigned, clustering key
    message_id      UUID,    -- UUIDv7
    sender_id       UUID,    -- UUIDv7
    content_type    TINYINT, -- 0=text, 1=image, 2=video, 3=audio, 4=file
    encrypted_content BLOB,  -- AES-256-GCM encrypted
    media_url       TEXT,
    reply_to_msg_id UUID,
    edit_version    INT,
    is_deleted      BOOLEAN,
    deleted_for     SET<UUID>,  -- user IDs who deleted "for me"
    reactions       MAP<TEXT, FROZEN<SET<UUID>>>,  -- emoji → user IDs
    ephemeral_ttl   INT,
    expiry_at       TIMESTAMP,
    link_preview    TEXT,       -- JSON, server-generated
    server_timestamp TIMESTAMP,
    PRIMARY KEY (conversation_id, sequence_num)
) WITH CLUSTERING ORDER BY (sequence_num DESC)
  AND compaction = {'class': 'TimeWindowCompactionStrategy'};
```

### offline_queue (pending delivery)
```sql
CREATE TABLE offline_queue (
    recipient_id UUID,       -- partition key
    sequence_num BIGINT,     -- from the source conversation
    conversation_id UUID,
    envelope_data BLOB,      -- serialized Protobuf Envelope
    created_at   TIMESTAMP,
    PRIMARY KEY (recipient_id, created_at, conversation_id)
) WITH CLUSTERING ORDER BY (created_at ASC)
  AND default_time_to_live = 2592000;  -- 30 days
```

### conversations (metadata)
```sql
CREATE TABLE conversations (
    conversation_id UUID PRIMARY KEY,
    type            TINYINT,  -- 0=direct, 1=group
    created_at      TIMESTAMP,
    last_message_at TIMESTAMP,
    last_sequence   BIGINT,
);

CREATE TABLE conversation_members (
    conversation_id UUID,
    user_id         UUID,
    role            TINYINT,  -- 0=member, 1=admin, 2=owner
    joined_at       TIMESTAMP,
    last_read_seq   BIGINT,   -- for unread count
    muted_until     TIMESTAMP,
    PRIMARY KEY (conversation_id, user_id)
);

-- Reverse lookup: which conversations is a user in?
CREATE TABLE user_conversations (
    user_id         UUID,
    last_message_at TIMESTAMP,
    conversation_id UUID,
    PRIMARY KEY (user_id, last_message_at, conversation_id)
) WITH CLUSTERING ORDER BY (last_message_at DESC);
```

## Redis Keys
- `conversation:{conv_id}:seq` — atomic sequence counter per conversation
- `blocked_by:{user_id}` — SET of user IDs who blocked this user, used for O(1) block check via SISMEMBER

## Sequence Number Assignment
```rust
// Atomic increment in Redis — guarantees ordering per conversation
async fn next_sequence(redis: &mut Connection, conv_id: &ConversationId) -> Result<i64> {
    let key = format!("conversation:{}:seq", conv_id);
    let seq: i64 = redis.incr(&key, 1).await?;
    Ok(seq)
}
```

## Edit Flow
```
1. Receive EDIT event with target_msg_id + new_content
2. Validate: sender == original sender, within 48h
3. Find message by conversation_id + message_id (secondary index or separate table)
4. Update: encrypted_content, edit_version += 1
5. Route EDIT event to all conversation members (same as SEND routing)
```

## Delete Flow
```
1. DELETE_FOR_ME: Add user_id to deleted_for set
2. DELETE_FOR_ALL: Set is_deleted = true (within 48h limit)
3. Route DELETE event to relevant recipients
```

## Delta Sync (SYNC_REQUEST)
```
1. Client sends SYNC_REQUEST { last_sequence: N }
2. For each conversation, query messages_by_conversation WHERE sequence_num > N
3. Also query offline_queue for this recipient
4. Batch into SYNC_RESPONSE messages (max 100 per batch)
5. Client processes and sends DELIVERY_ACK
6. Delete from offline_queue
```

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
tokio = { workspace = true }
scylla = { workspace = true }
rdkafka = { workspace = true }
redis = { workspace = true }
prost = { workspace = true }
```

## IMPORTANT
- sequence_num is the ONLY ordering guarantee — not timestamps
- ALWAYS encrypt before writing to ScyllaDB
- Use batch statements for multi-table writes (logged batch for atomicity)
- Partition sizing: if a conversation exceeds ~100MB, consider time-bucketing
- The offline_queue TTL (30 days) means very old undelivered messages are lost — this is by design
