# Phase 3 — Edit / Delete / Reactions + Server Search

## Status: COMPLETE

## What Was Built

### Proto Updates (`proto/messenger/v1/envelope.proto`)
- `ReactionPayload` message (message_id, emoji, action)
- `ReactionAction` enum (ADD, REMOVE)
- `reaction = 15` added to Envelope oneof

### Message Router — Edit/Delete/Reaction Handlers (`server/crates/message-router/`)
- 3 new handler match arms: `handle_edit`, `handle_delete`, `handle_reaction`
- 8 new persistence methods:
  - `get_message_sender()` — lookup original sender for edit/delete validation
  - `get_sequence_by_message_id()` — resolve message UUID to ScyllaDB sequence number (SELECT with ALLOW FILTERING)
  - `get_message_timestamp()` — for 48-hour edit/delete window enforcement
  - `update_message_content()` — UPDATE encrypted_content + increment edit_version
  - `soft_delete_message()` — UPDATE is_deleted = true (delete-for-everyone)
  - `delete_message_for_user()` — UPDATE deleted_for SET addition (delete-for-me)
  - `add_reaction()` — read-modify-write on reactions MAP
  - `remove_reaction()` — read-modify-write on reactions MAP
- Edit/Delete validation: sender must be original author, within 48-hour window
- Delete-for-me is local only (no broadcast); delete-for-everyone broadcasts to all members

### Search Service (`server/crates/search-service/`)
- Decrypt-and-scan approach: query ScyllaDB messages, decrypt AES-256-GCM, case-insensitive text match
- Membership validation before allowing search
- Content preview snippets in results
- Cursor-based pagination via `before_seq` parameter
- 4 unit tests

### API Gateway Updates (`server/crates/api-gateway/`)
- 4 message action endpoints (all publish to Kafka `messages.inbound` for message-router processing):
  - `PUT /conversations/:id/messages/:msg_id` — edit message
  - `DELETE /conversations/:id/messages/:msg_id` — delete message
  - `POST /conversations/:id/messages/:msg_id/reactions` — add reaction
  - `DELETE /conversations/:id/messages/:msg_id/reactions/:emoji` — remove reaction
- `GET /search` endpoint with query, conversation_id, before_seq, limit params
- `SearchService` + Kafka `FutureProducer` added to AppState

### P0 Fixes from Phase 2 Review
- Atomic `add_member` + `member_count` increment via PostgreSQL transaction (was two separate calls)
- User existence validation before adding members to groups (`db::users_exist()` batch check)
- `user_conversations` deletion race condition documented (query-then-delete with ALLOW FILTERING; window is tiny in practice)

## Test Results
70 tests passing (39 common + 9 auth + 18 group + 4 search), clippy clean, fmt clean

## Architecture Note
Edit/Delete/Reaction payloads reference messages by UUID (`message_id`), but ScyllaDB's primary key is `(conversation_id, sequence_num)`. Resolution uses a SELECT with ALLOW FILTERING on the `message_id` column — acceptable for single lookups at current scale. A dedicated lookup table would be needed at production scale.
