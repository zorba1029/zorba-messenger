# Zorba Messenger — Master Plan & Progress

## Completed Work (v0.5.0)

### Phase A: TypeScript Migration + Telegram UI Redesign — DONE
- All `.jsx`/`.js` → `.tsx`/`.ts` with strict mode `tsconfig.json`
- Type definitions in `src/types/api.ts` and `src/types/ws.ts`
- Telegram-style dark UI with `themeStore.ts` + Tailwind `dark:` variants
- New components: ChatHeader, SidebarHeader, UserProfileDrawer, Avatar, ContextMenu
- New libs: `colors.ts` (deterministic avatar colors), `time.ts` (relative timestamps)
- ErrorBoundary in `main.tsx` for graceful crash recovery
- `vite.config.ts` with `@/*` path alias

### Phase B: Server-Side Conversation Settings — DONE
- ScyllaDB migration 003: `user_conversation_settings` (per-user pin/archive state)
- `ConversationSummary` enriched: `last_sequence`, `last_read_seq`, `muted_until`, `unread_count`, `is_pinned`, `pinned_at`, `is_archived`
- API endpoints: `PUT /pin`, `PUT /mute`, `PUT /archive`, `POST /read`
- Web client: server-backed `pinConversation()`, `muteConversation()`, `archiveConversation()`, `markRead()` with optimistic updates + rollback

### Phase C: Contacts & Block Enforcement — DONE
- PG migration 010: `contacts` table (user_id + contact_id PK, display_name, is_blocked)
- API endpoints: `GET/POST /contacts`, `DELETE/PUT /contacts/{id}`, `PUT /contacts/{id}/block`
- Redis `blocked_by:{user_id}` SET for O(1) block check
- Message-router: `SISMEMBER blocked_by:{recipient} sender_id` before delivery — blocked messages silently dropped
- `redis_keys.rs`: `blocked_by(user_id)` function + test
- Web client: `contactStore.ts`, `ContactsPanel.tsx`

### Phase D: User Settings — DONE
- PG migration 009: `user_settings` table (theme, language, notification_sound, notification_preview, send_read_receipts)
- API endpoints: `GET/PUT /users/me/settings`
- Web client: `settingsStore.ts` syncs with themeStore

### Phase E: Conversation Deletion — DONE
- `DELETE /api/v1/conversations/{id}` for ALL members
- Deletes from 4 ScyllaDB tables: user_conversations, conversation_members, user_conversation_settings, conversations
- ScyllaDB constraint: must scan `user_conversations` to find `last_message_at` (can't skip clustering key)
- Real-time notification: Redis presence lookup → Kafka GROUP_EVENT/GroupDeleted → WebSocket → client refetches
- Web client: `removeConversation()` with optimistic update + rollback, `GROUP_EVENT` handler

### Bug Fixes Applied
- React hooks order in ChatView.tsx — `useMemo(participantMap)` was after early return (caused "Rendered more hooks" crash)
- React hooks order in ChatHeader.tsx — `useAuthStore` after conditional return
- Added ErrorBoundary to prevent blank screen on React crashes

---

## Current State (as of v0.5.0)
- **108 server tests** passing (40 common + 23 auth + 18 group + 4 search + 20 media + 3 push)
- All crates compile, clippy clean, fmt clean
- Web client TypeScript strict mode clean (`npx tsc --noEmit`)
- PG migrations: 001–010 | ScyllaDB migrations: 001–003
- Docker infra: PG, ScyllaDB, Redis, Kafka, MinIO

---

## v0.6.0 — COMPLETE

### Step 1: Verify Message Decryption in REST — DONE (already worked)
- [x] **Decryption code verified** — `conversations.rs` decrypts `encrypted_content` via `crypto::decrypt()` + decodes protobuf Envelope + extracts `msg.text`. Both message-router and api-gateway use the same `encryption_key` from config. Needs E2E verification with live infra.

### Step 2: Update Conversation Metadata on New Messages — DONE
- [x] **Added `update_conversation_metadata()`** to `persistence.rs` — updates `conversations` table (`last_message_at`, `last_sequence`) and re-inserts `user_conversations` rows for each member (delete old + insert new, needed because PK includes `last_message_at`).
- [x] **Updated `handle_send()`** in `router.rs` — calls `update_conversation_metadata()` after `persist_message()`, using the member list already fetched for routing.

### Step 3: SYNC_REQUEST/SYNC_RESPONSE (Delta Sync) — DONE
- [x] **Proto**: Added `SyncRequestPayload` message to `envelope.proto` with `map<string, int64> last_sequences` and `int32 batch_size`. Added `sync_request = 17` to Envelope oneof.
- [x] **Persistence**: Added `get_messages_after_sequence()` — queries `messages_by_conversation WHERE sequence_num > ? ORDER BY sequence_num ASC LIMIT ?`, decrypts each message.
- [x] **Router**: Implemented `handle_sync_request()` — extracts SyncRequestPayload, validates membership per conversation, queries missed messages, routes each back to requester.
- [x] **Web client**: Added `sendSyncRequest()` to `ws.ts`. Updated `wsStore.ts` connected handler to send SYNC_REQUEST with last known sequences per conversation on reconnect.
- [x] **Regenerated** protobuf code for both Rust (`messenger.v1.rs`) and web client (`proto.js`).

### Step 4: Minor Cleanups — DONE
- [x] Root CLAUDE.md: common tests 39 → 40, Phase 4 label "COMPLETE"
- [x] message-router CLAUDE.md: status 98% → 100%, documented SEND metadata update + SYNC_REQUEST handler

---

## Future Work (after v0.6.0)

### Production Readiness
- [ ] **Rate limiting middleware** — tower RateLimitLayer on api-gateway (100 req/min per user)
- [ ] **Real readiness checks** — /ready should verify PG, Redis, ScyllaDB, Kafka connectivity
- [ ] **Push notifications** — FCM/APNs integration for offline message delivery (push-service currently dev-mode logging only)
- [ ] **OpenAPI annotations** — utoipa annotations on all endpoints
- [ ] **Integration tests** — against real DB/Kafka/Redis

### Client Expansion
- [ ] **Desktop client** (Phase 6) — Tauri v2, reuse web-client UI
- [ ] **Mobile apps** (Phase 7) — iOS (SwiftUI) + Android (Kotlin/Compose), separate native codebases
- [ ] **K8s deployment** (Phase 8) — Kubernetes manifests, load testing

### Advanced Features
- [ ] **E.164 phone validation** — currently only checks `+` prefix
- [ ] **Contact hash sync** — client hashes contacts, server matches against known users
- [ ] **Ephemeral messages** — ScyllaDB TTL support based on ephemeral_ttl field
- [ ] **Secret chat** (Phase 9) — 1:1 E2EE with Signal Protocol
