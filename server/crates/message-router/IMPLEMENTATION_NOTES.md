# Message Router — Implementation Notes

## What Was Built
- **main.rs**: Kafka consumer loop setup, connects ScyllaDB + Redis + Kafka
- **router.rs**: MessageRouter with full event type dispatch — SEND, ACK, DELIVERY_ACK, READ_RECEIPT, EDIT, DELETE, REACTION, CALL_SIGNAL, SYNC_REQUEST (deferred)
- **persistence.rs**: ScyllaDB persistence layer with 14 methods:
  - `persist_message` — encrypt and store to messages_by_conversation
  - `get_conversation_members` — query conversation_members table
  - `enqueue_offline_message` — write to offline_queue
  - `update_last_read_seq` — update last_read_seq for READ_RECEIPT
  - `validate_conversation_exists` — check conversations table
  - `validate_membership` — check conversation_members table
  - `encryption_key` — expose key for re-encryption during edits
  - `get_sequence_by_message_id` — resolve message_id to sequence_num (ALLOW FILTERING)
  - `get_message_sender` — get original sender for ownership validation
  - `get_message_timestamp` — get server_timestamp for 48h window check
  - `update_message_content` — update encrypted_content + increment edit_version
  - `soft_delete_message` — set is_deleted=true for delete-for-everyone
  - `delete_message_for_user` — add user to deleted_for set for delete-for-me
  - `add_reaction` / `remove_reaction` — read-modify-write on MAP<TEXT, FROZEN<SET<UUID>>>
- **routing.rs**: Presence lookup in Redis, online routing via Kafka outbound (messages.outbound.{server_id}), offline routing to offline_queue
- **sequence.rs**: Atomic Redis INCR per conversation for sequence numbers
- **schema/messages.cql**: All 5 ScyllaDB tables (legacy copy, canonical at `server/migrations/scylla/`)
- Binary crate — Kafka consumer only, no HTTP port

## Design Decisions
- 48-hour edit/delete window enforced server-side (EDIT_DELETE_WINDOW_MS constant)
- EDIT re-encrypts new content before storing (server-side AES-256-GCM)
- EDIT reads current edit_version and increments (read-modify-write)
- DELETE supports two modes: delete-for-everyone (soft delete, broadcast) and delete-for-me (add to deleted_for set, no broadcast)
- REACTION uses read-modify-write because ScyllaDB MAP<TEXT, FROZEN<SET<UUID>>> requires full value replacement
- CALL_SIGNAL is ephemeral: relayed directly to target user with no persistence
- ACK events are no-ops (message already persisted and routed by SEND handler)
- All message handlers validate sender membership before processing

## Resolved Issues (Phases 1-4)
- [x] P0: Recipient resolution implemented — queries conversation_members table, routes to each member except sender
- [x] P0: CQL syntax error fixed — trailing comma removed from conversations table
- [x] P0: Sender/conversation validation implemented — validates conversation exists + sender membership before processing SEND events
- [x] P1: DELIVERY_ACK routed back to original sender for double-check UI
- [x] P1: READ_RECEIPT updates last_read_seq in ScyllaDB and routes to original sender for blue check
- [x] P2: EDIT handling implemented (Phase 3) — validates sender ownership + 48h window, re-encrypts, updates edit_version, broadcasts to members
- [x] P2: DELETE handling implemented (Phase 3) — delete-for-everyone (soft delete + broadcast) and delete-for-me (add to deleted_for set)
- [x] P2: REACTION handling implemented (Phase 3) — add/remove emoji reactions via read-modify-write, membership validation, broadcast
- [x] CALL_SIGNAL handling implemented (Phase 4) — relay to target_user_id, ephemeral (no persistence)
- [x] Block enforcement implemented (v0.5.0) — SEND handler checks `SISMEMBER blocked_by:{recipient} sender_id` before routing; blocked messages silently skipped (sender still gets ACK)

## Remaining TODOs
- [ ] P1: SYNC_REQUEST/SYNC_RESPONSE for delta sync — clear TODO in router.rs with implementation notes (query messages WHERE sequence_num > last_sequence, batch into SYNC_RESPONSE, deliver to requester)
- [ ] P1: Update conversation metadata on new messages (conversations.last_message_at, conversations.last_sequence, user_conversations)
- [ ] P2: Trigger push notifications for offline messages (write to notifications.pending Kafka topic)
- [ ] P2: Ephemeral message TTL support (set ScyllaDB TTL based on ephemeral_ttl field)
- [ ] P2: Integration tests with real ScyllaDB/Kafka/Redis
- [ ] P2: get_sequence_by_message_id uses ALLOW FILTERING — consider adding a secondary index or separate lookup table for better performance at scale

## Test Coverage
- 0 unit tests (all methods depend on ScyllaDB/Kafka/Redis connections)
- Tested via manual E2E: send message -> persisted -> routed to recipient -> DELIVERY_ACK -> READ_RECEIPT -> edit -> delete -> reaction
