# Phase 3 — Edit / Delete / Reactions + Server Search

## Branch: `feat/phase3-edit-delete-reactions-search`

## Overview
Phase 3 adds message editing, deletion (for-me and for-all), emoji reactions, and server-side message search. It also fixes P0 issues discovered during Phase 2 review.

## What Already Exists
- **Proto**: `EditPayload`, `DeletePayload` in `envelope.proto`; `EventType::Edit`, `Delete`, `Reaction` in `common.proto`
- **ScyllaDB schema**: `edit_version INT`, `is_deleted BOOLEAN`, `deleted_for SET<UUID>`, `reactions MAP<TEXT, FROZEN<SET<UUID>>>` columns in `messages_by_conversation`
- **Message router**: Kafka consumer framework handles SEND, ACK, DELIVERY_ACK, READ_RECEIPT. Needs new match arms for Edit/Delete/Reaction.
- **Search service**: Empty stub crate at `server/crates/search-service/`

## Part A — P0 Fixes from Phase 2 Review

### A1. Fix `user_conversations` deletion race condition
**File**: `server/crates/group-service/src/scylla.rs`
**Problem**: `remove_conversation_member()` queries `user_conversations` for `last_message_at`, then deletes using that value. Between query and delete, `last_message_at` could change.
**Fix**: Instead of querying then deleting, delete ALL rows for this (user_id, conversation_id) combination. Since `last_message_at` is part of the primary key, we need to either:
- Query all rows and delete each, OR
- Keep `user_conversations` rows even after member removal (mark as inactive), OR
- Use a simpler primary key: `(user_id, conversation_id)` with `last_message_at` as a regular column
**Decision**: Query and delete in a batch — it's a rare operation and the race window is tiny in practice. Add a comment noting the limitation.

### A2. Make `add_member` + `member_count` increment atomic
**File**: `server/crates/group-service/src/service.rs`
**Problem**: `db::add_member()` and `db::increment_member_count()` are separate calls. If the second fails, count is wrong.
**Fix**: Wrap both in a single PostgreSQL transaction.

### A3. Add user existence validation
**File**: `server/crates/group-service/src/service.rs`
**Problem**: `add_members()` doesn't verify user_ids exist in the `users` table before adding to group.
**Fix**: Add a `db::users_exist()` function that checks all user_ids in one query.

## Part B — Message Router: Edit/Delete/Reaction Handlers

### B1. New persistence methods
**File**: `server/crates/message-router/src/persistence.rs`

New methods on `PersistenceService`:
- `get_message_sender(conversation_id, sequence_num) -> Result<Option<UserId>>` — lookup original sender for edit/delete validation
- `update_message_content(conversation_id, sequence_num, encrypted_content) -> Result<()>` — UPDATE encrypted_content, edit_version = edit_version + 1
- `soft_delete_message(conversation_id, sequence_num) -> Result<()>` — UPDATE is_deleted = true
- `delete_message_for_user(conversation_id, sequence_num, user_id) -> Result<()>` — UPDATE deleted_for = deleted_for + {user_id}
- `add_reaction(conversation_id, sequence_num, emoji, user_id) -> Result<()>` — UPDATE reactions[emoji] = reactions[emoji] + {user_id}
- `remove_reaction(conversation_id, sequence_num, emoji, user_id) -> Result<()>` — UPDATE reactions[emoji] = reactions[emoji] - {user_id}

### B2. Router handlers
**File**: `server/crates/message-router/src/router.rs`

New match arms in `process_message()`:
- `EventType::Edit => self.handle_edit(envelope, payload).await`
- `EventType::Delete => self.handle_delete(envelope, payload).await`
- `EventType::Reaction => self.handle_reaction(envelope, payload).await`

#### handle_edit
1. Parse conversation_id, sender_id from envelope
2. Parse EditPayload from oneof (message_id, new_content, edited_at)
3. Find message by message_id — need to resolve sequence_num from message_id
4. Validate: sender == original message sender
5. Validate: edited_at - original timestamp < 48 hours
6. Encrypt new content with AES-256-GCM
7. Update in ScyllaDB: `update_message_content()`
8. Broadcast edited envelope to all conversation members (except sender)

#### handle_delete
1. Parse conversation_id, sender_id from envelope
2. Parse DeletePayload (message_id, delete_for_everyone, deleted_at)
3. If delete_for_everyone:
   - Validate: sender == original sender, within 48h
   - Call `soft_delete_message()`
   - Broadcast DELETE event to all members
4. If delete_for_me:
   - Call `delete_message_for_user()` with sender_id
   - No broadcast needed (only affects this user)

#### handle_reaction
1. Parse conversation_id, sender_id from envelope
2. Parse ReactionPayload (message_id, emoji, action)
3. Validate: sender is conversation member (already checked for most events)
4. If action == ADD: `add_reaction()`
5. If action == REMOVE: `remove_reaction()`
6. Broadcast REACTION event to all members (except sender)

### B3. Message ID to Sequence Number Resolution
**Problem**: Edit/Delete/Reaction payloads reference messages by `message_id` (UUID), but ScyllaDB primary key is `(conversation_id, sequence_num)`.
**Solution**: Add a secondary index or a lookup table:
- Option A: ScyllaDB secondary index on `message_id` column (simple, works for low-cardinality lookups)
- Option B: Separate `message_lookup` table: `(conversation_id, message_id) -> sequence_num`
**Decision**: Use a ScyllaDB query with ALLOW FILTERING for now (Phase 1 search approach). At scale, add a lookup table.
Actually, better: add `get_sequence_by_message_id()` using a simple SELECT with ALLOW FILTERING on the `message_id` column. This is fine for single lookups.

## Part C — Proto: Add ReactionPayload

### C1. New proto message
**File**: `proto/messenger/v1/envelope.proto`

```protobuf
// ReactionPayload for adding/removing emoji reactions
message ReactionPayload {
  // Message ID being reacted to
  string message_id = 1;
  // Emoji character (e.g., "👍", "❤️")
  string emoji = 2;
  // Action type
  ReactionAction action = 3;
}

enum ReactionAction {
  REACTION_ACTION_UNSPECIFIED = 0;
  REACTION_ADD = 1;
  REACTION_REMOVE = 2;
}
```

### C2. Add to Envelope oneof
```protobuf
oneof payload {
  ...
  ReactionPayload reaction = 15;
}
```

### C3. Regenerate proto
Run `cd proto && buf generate`

## Part D — Search Service

### D1. Approach
Since messages are encrypted at rest with AES-256-GCM, search requires:
1. Query messages from ScyllaDB for the given conversation
2. Decrypt each message
3. Text match against search query
4. Return matching results with context

This is a scan-and-filter approach — acceptable for Phase 3 at small scale. At scale, a search index (Elasticsearch/Meilisearch) would be needed.

### D2. Implementation
**File**: `server/crates/search-service/src/`

- `service.rs` — `SearchService` struct with ScyllaDB session + encryption key
- `models.rs` — `SearchRequest`, `SearchResult`, `SearchHit`
- `lib.rs` — module exports

SearchService methods:
- `search(conversation_id, query, user_id, before_seq, limit) -> Result<Vec<SearchHit>>`
  1. Validate user is member of conversation
  2. Query messages (up to 1000 rows, paginated by before_seq)
  3. Decrypt each message
  4. Case-insensitive text match
  5. Return matches with message metadata

### D3. Dependencies
Add to search-service/Cargo.toml: `scylla`, `messenger-common` (with axum feature)

## Part E — API Gateway: New Endpoints

### E1. Message action routes
**File**: `server/crates/api-gateway/src/routes/messages.rs` (NEW)

- `PUT /conversations/:id/messages/:msg_id` — edit message
- `DELETE /conversations/:id/messages/:msg_id?for_everyone=bool` — delete message
- `POST /conversations/:id/messages/:msg_id/reactions` — add reaction
- `DELETE /conversations/:id/messages/:msg_id/reactions/:emoji` — remove reaction

These endpoints publish events to Kafka `messages.inbound` (same as WebSocket client would), so the message-router processes them.

### E2. Search route
**File**: `server/crates/api-gateway/src/routes/search.rs` (NEW)

- `GET /search?q=...&conversation_id=...&before_seq=...&limit=...`

Requires: conversation_id (mandatory), query string, pagination params.

### E3. Dependencies
Add to api-gateway/Cargo.toml: `messenger-search-service`, `rdkafka`

## Team Structure

### Agent 1: `router-impl` — P0 fixes + Message Router handlers
**Owns**: `group-service/src/scylla.rs`, `group-service/src/service.rs`, `group-service/src/db.rs`, `message-router/src/persistence.rs`, `message-router/src/router.rs`

### Agent 2: `proto-search` — Proto updates + Search service
**Owns**: `proto/messenger/v1/envelope.proto`, `search-service/src/*`

### Agent 3: `api-endpoints` — New API routes
**Owns**: `api-gateway/src/routes/messages.rs`, `api-gateway/src/routes/search.rs`, `api-gateway/Cargo.toml`, `api-gateway/src/main.rs`

## Execution Order
1. Agent 2 (proto-search) first — proto changes needed by Agent 1 and 3
2. Agent 1 (router-impl) + Agent 3 (api-endpoints) in parallel after proto is ready
3. Final: build verification, clippy, fmt, test

## Verification
1. `cargo build --workspace` — compiles
2. `cargo test --workspace` — all existing + new tests pass
3. `cargo clippy --workspace -- -D warnings` — clean
4. `cargo fmt --all -- --check` — clean
5. Manual E2E test: send message → edit → delete → react → search
