# Messenger - Production-Scale Messaging Platform

## Project Overview
Production-scale messaging system on par with KakaoTalk/Telegram/WhatsApp. Designed for 100M users, built incrementally.

## Tech Stack
- **Server**: Rust (Tokio + Axum), Protobuf for wire format
- **Message Broker**: Kafka (KRaft mode, no ZooKeeper)
- **Message Store**: ScyllaDB (LSM-tree, p99 15ms)
- **User DB**: PostgreSQL
- **Cache/Presence**: Redis 7.x (or Valkey)
- **File Storage**: MinIO (dev) → S3 + CloudFront (prod)
- **Web Client**: React 19 + TypeScript + Vite 6 + Zustand 5 + Tailwind CSS 4, protobufjs for WebSocket frames
- **Desktop Client**: Tauri v2 (Rust + WebView, reuses web-client UI)
- **Android**: Kotlin + Coroutines + Jetpack Compose (standalone, no KMP)
- **iOS**: Swift + SwiftUI (standalone, no KMP)
- **NO KMP**: Separate native codebases for Android and iOS (simpler, more idiomatic)
- **Infra**: Kubernetes (OrbStack local → AWS prod via Kustomize)

## Architecture Decisions
- **NO E2EE** for general chat — server-side AES-256 + TLS (Telegram/KakaoTalk model)
- Secret chat (1:1 E2EE) deferred to Phase 9
- **UUIDv7** for ALL IDs (message_id, conversation_id, user_id, event_id) — time-sortable, RFC 9562
- **Protobuf** for all wire messages (not JSON)
- **Sequence numbers** per conversation, server-assigned, for message ordering
- **Delta Sync** for offline reconnection (last_sequence based)

## ID Convention — IMPORTANT
ALL entity IDs use UUIDv7 via `uuid` crate v1 with `v7` feature. Never use UUIDv4.
```rust
use uuid::Uuid;
let id = Uuid::now_v7(); // time-sortable, 48-bit ms timestamp prefix
```
Wrap in newtype: `MessageId(Uuid)`, `UserId(Uuid)`, `ConversationId(Uuid)`

## Encryption Model
- TLS 1.3 for transport
- Server-side AES-256-GCM for stored messages (key via config/KMS)
- Server CAN read messages → enables search, link preview, moderation
- NO client-side encryption for general chat

## Project Structure
```
messenger/
├── CLAUDE.md              ← YOU ARE HERE (root context)
├── proto/                 ← Protobuf schemas (shared across all clients)
├── server/                ← Rust workspace (all backend services)
│   ├── crates/common/     ← Shared types, UUIDv7, config, errors
│   ├── crates/api-gateway/
│   ├── crates/connection-server/
│   ├── crates/message-router/
│   ├── crates/presence-service/
│   ├── crates/group-service/
│   ├── crates/media-service/
│   ├── crates/auth-service/
│   ├── crates/push-service/
│   └── crates/search-service/
├── web-client/            ← Browser chat client (TypeScript + React + WebSocket)
├── desktop-client/        ← Tauri v2 desktop app (macOS/Windows/Linux)
├── mobile/
│   ├── android/           ← Kotlin + Jetpack Compose (standalone)
│   └── ios/               ← Swift + SwiftUI (standalone)
├── k8s/                   ← Kubernetes manifests (Kustomize)
│   ├── base/
│   └── overlays/{local,staging,production}/
├── scripts/               ← Setup, seed, load-test scripts
└── docs/                  ← Architecture docs, API specs
```

## Build & Run Commands
```bash
# Server (Rust)
cd server && cargo build --workspace
cd server && cargo test --workspace
cd server && cargo run --bin api-gateway
cd server && cargo clippy --workspace -- -D warnings
cd server && cargo fmt --all -- --check

# Protobuf generation
cd proto && buf generate

# Local infra (Docker Compose for dev)
docker compose -f docker-compose.dev.yml up -d

# Web client
cd web-client && npm install && npm run proto:gen && npm run dev
# Opens at http://localhost:3000 (Vite proxy handles CORS)

# Desktop client (Tauri)
cd desktop-client && cargo tauri dev

# K8s local (OrbStack)
kubectl apply -k k8s/overlays/local/
```

## Message Lifecycle
```
PENDING → SENT (✓) → DELIVERED (✓✓) → READ (blue check)
    ↓         ↓           ↓                ↓
  FAILED   (retry)    EDITED (N times)  DELETED (for me/all)
                                        EXPIRED (ephemeral)
```

## Protobuf Envelope (Core Wire Format)
```protobuf
message Envelope {
  string event_id = 1;         // UUIDv7
  EventType type = 2;          // SEND, ACK, DELIVERY_ACK, READ_RECEIPT, EDIT, DELETE, TYPING, SYNC_REQUEST, SYNC_RESPONSE, CALL_SIGNAL
  string conversation_id = 3;  // UUIDv7
  string sender_id = 4;        // UUIDv7
  int64 timestamp = 5;         // unix ms
  MessageContent payload = 6;
  ServerMetadata server_meta = 7;
}
```

## Development Phases
1. **Phase 1** (2-3w): 1:1 text + offline delivery + read receipts — **COMPLETE**
2. **Phase 2** (2w): Group chat + member management — **COMPLETE**
3. **Phase 3** (2w): Edit/delete/reactions + server search — **COMPLETE**
4. **Phase 4** (2w): Media transfer + push + call signaling — **COMPLETE**
5. **Phase 5**: Web client (React SPA) + E2E infra smoke test — **COMPLETE**
6. **Phase 6**: Desktop client (Tauri v2) — reuse web-client UI
7. **Phase 7**: Mobile apps — iOS (SwiftUI) + Android (Kotlin/Compose), separate codebases
8. **Phase 8**: K8s deployment + load testing
9. **Phase 9** (optional): Secret chat (1:1 E2EE)

## Phase 1 Status — COMPLETE
1:1 text messaging, offline delivery, read receipts working end-to-end. All P0/P1 fixed.

## Phase 2 Status — COMPLETE
Group chat + member management. 10 API endpoints, role-based permissions, invite system. E2E tested.

## Phase 3 Status — COMPLETE
Edit/delete/reactions + server search. All P0 fixes from Phase 2 review applied.

## Phase 4 Status — MEDIA + PUSH + CALLS IMPLEMENTED
Media upload via presigned URLs, push notification device management (dev mode), call signaling relay.

### What Works (Phase 1 + 2 + 3 + 4)
- **Proto**: Envelope with 11 payload types (message, ack, delivery_ack, read_receipt, edit, delete, typing, presence, group_event, reaction, call_signal) + CallSignalType enum
- **Common**: UUIDv7 IDs (MessageId, UserId, ConversationId, EventId, GroupId), config, crypto, errors, time, redis_keys — 39 tests
- **Auth**: Phone+OTP + email/nickname+password login, JWT via Ed25519 with HKDF key derivation, timing-safe OTP, Argon2id password hashing, registration completion flow, phone/email masking — 23 tests
- **Connection server**: JWT auth on WS connect, bounded channels (1000), ping/pong keepalive
- **Message router**: SEND/ACK/DELIVERY_ACK/READ_RECEIPT/EDIT/DELETE/REACTION/CALL_SIGNAL handlers with validation, 8 persistence methods. CALL_SIGNAL is ephemeral (no persistence, relay only)
- **API Gateway**: JWT auth middleware, user profile (with nickname, registration_complete, phone_masked, email_masked), user lookup by ID, user search by nickname prefix, group CRUD (10 endpoints), conversation routes with participant enrichment (ScyllaDB + PG batch fetch), conversation settings routes (pin/mute/archive/read), DELETE /conversations/{id} with real-time Kafka notification to other members via GROUP_EVENT, contact CRUD + block, user settings GET/PUT, message actions (4 endpoints via Kafka), search endpoint, 3 media routes, 3 device routes, complete-registration route. AppState includes AuthService, MediaService, PushService, StorageService, Redis ConnectionManager
- **Group service**: Full lifecycle with role-based permissions, invite system, rate limiting, atomic member+count, user existence validation
- **Search service**: Decrypt-and-scan with membership validation, content preview snippets, cursor pagination
- **Media service**: S3/MinIO presigned URL upload flow (initiate, upload, complete), PostgreSQL CRUD for media_uploads, file validation (type + size), StorageService with aws-sdk-s3 — 20 tests
- **Push service**: Device registration/listing/unregistration via PostgreSQL, dev-mode push logging — 3 tests
- **Conversation settings**: Server-side pin (max 5), mute (via muted_until), archive, mark-read (last_read_seq), unread_count computed from last_sequence - last_read_seq
- **Conversation deletion**: DELETE /conversations/{id} removes conversation for ALL members (ScyllaDB user_conversations, conversation_members, user_conversation_settings, conversations) + real-time notification to other members via Kafka GROUP_EVENT
- **Contacts**: CRUD + block/unblock with Redis blocked_by SET for O(1) message-router block check
- **User settings**: Synced preferences (theme, language, notifications, read receipts) in PostgreSQL
- **Block enforcement**: message-router checks SISMEMBER blocked_by:{recipient} before delivery
- **Presence**: Redis with Pub/Sub fan-out
- **Infra**: Docker Compose with local .data/ bind mounts, PG migrations through 010
- **Tests**: 108 passing unit tests, clippy clean, fmt clean

## Phase Completion Criteria
Before moving to the next phase, ALL of these must pass:
1. `cargo build --workspace`, `cargo clippy`, `cargo fmt`, `cargo test` all clean
2. All P0 bugs from previous phase fixed
3. E2E smoke test: register → login → WS connect → send message → recipient receives
4. Docker Compose infra + all binaries start without crash

## Local Development

### Prerequisites
- Rust (via rustup), Docker (OrbStack recommended), buf, protoc

### Start Infrastructure
```bash
docker compose -f docker-compose.dev.yml up -d
# Starts: PostgreSQL:5432, ScyllaDB:9042, Redis:6379, Kafka:9092, MinIO:9000
```

### Service Port Assignments
| Service | Port | Protocol |
|---------|------|----------|
| web-client | 3000 | HTTP (static files) |
| api-gateway | 9090 | HTTP |
| connection-server | 9091 | WebSocket |
| message-router | (none) | Kafka consumer only |
| PostgreSQL | 5432 | TCP |
| ScyllaDB | 9042 | CQL |
| Redis | 6379 | TCP |
| Kafka | 9092 | TCP |
| MinIO | 9000 | HTTP |

### Binary vs Library Crates
**Binaries** (have `main.rs`, run as separate processes):
- `api-gateway` — HTTP REST server
- `connection-server` — WebSocket server
- `message-router` — Kafka consumer (no HTTP)

**Libraries** (used as dependencies by other crates):
- `common` — shared types, config, crypto, errors, proto
- `auth-service` — used by api-gateway
- `presence-service` — used by connection-server
- `group-service` — used by api-gateway
- `media-service` — used by api-gateway (presigned URL uploads)
- `push-service` — used by api-gateway (device management)
- `search-service` — used by api-gateway

### Database Migrations
Schemas are in `server/migrations/` (canonical source of truth):
- PostgreSQL: `server/migrations/pg/001_create_users.sql` through `010_create_contacts.sql` (includes `009_create_user_settings.sql`, `010_create_contacts.sql`)
- ScyllaDB: `server/migrations/scylla/001_create_keyspace.cql`, `002_create_tables.cql`, `003_user_conversation_settings.cql`
- Legacy copy: `server/crates/message-router/schema/messages.cql` (kept in sync)
- TODO: Add `sqlx migrate` for PostgreSQL, CQL scripts runner for ScyllaDB

## Agent Teams Structure
When using Claude Code Agent Teams, spawn teammates per domain:
- **proto-engineer**: Proto schemas in `proto/` — buf lint/generate
- **backend-core**: `common/`, `connection-server/`, `message-router/` — core messaging pipeline
- **backend-api**: `api-gateway/`, `auth-service/` — REST API + auth
- **infra-engineer**: `k8s/`, `scripts/`, Docker Compose — infrastructure

Client teams:
- **team-web**: Browser chat client (`web-client/`) — TypeScript + React + WebSocket + protobuf.js
- **team-desktop**: Tauri desktop app (`desktop-client/`) — reuse web UI + Rust backend
- **team-android**: Kotlin + Jetpack Compose (`mobile/android/`) — standalone native app
- **team-ios**: Swift + SwiftUI (`mobile/ios/`) — standalone native app
- **team-infra**: K8s manifests + monitoring (`k8s/`)

## Git Convention
- Branch: `feat/`, `fix/`, `refactor/`, `docs/`
- Commit: conventional commits (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`)
- PR per feature, squash merge

## Error Handling
Use `thiserror` for library errors, `anyhow` for application errors.
All services return structured errors with trace_id for distributed tracing.

## Testing Strategy
- Unit tests: `#[cfg(test)]` modules in each file (108 passing)
- Integration tests: `server/tests/integration/`
- E2E tests: web-client manual testing against local Docker Compose infra
- Load tests: k6 scripts in `scripts/`
- Android: JUnit + Compose UI tests (emulator)
- iOS: XCTest + SwiftUI previews (iPhone)

## IMPORTANT Rules
- NEVER use `unwrap()` in production code. Use `?` operator or explicit error handling.
- NEVER use UUIDv4. Always UUIDv7 via `Uuid::now_v7()`.
- ALL public APIs must have OpenAPI docs via `utoipa`.
- ALL database operations must be async.
- Protobuf is the ONLY wire format. No JSON for real-time messages.
- Run `cargo clippy` and `cargo fmt` before every commit.
