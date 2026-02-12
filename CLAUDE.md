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
- **Mobile Shared**: Kotlin Multiplatform (KMP)
- **Android UI**: Jetpack Compose
- **iOS UI**: SwiftUI
- **Infra**: Kubernetes (OrbStack local → AWS prod via Kustomize)

## Architecture Decisions
- **NO E2EE** for general chat — server-side AES-256 + TLS (Telegram/KakaoTalk model)
- Secret chat (1:1 E2EE) deferred to Phase 6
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
├── proto/                 ← Protobuf schemas (shared across server + mobile)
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
├── mobile/
│   ├── shared/            ← KMP shared module
│   ├── android/           ← Jetpack Compose app
│   └── ios/               ← SwiftUI app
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

# K8s local (OrbStack)
kubectl apply -k k8s/overlays/local/

# Mobile
cd mobile/shared && ./gradlew check
cd mobile/android && ./gradlew installDebug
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
  EventType type = 2;          // SEND, ACK, DELIVERY_ACK, READ_RECEIPT, EDIT, DELETE, TYPING, SYNC_REQUEST, SYNC_RESPONSE
  string conversation_id = 3;  // UUIDv7
  string sender_id = 4;        // UUIDv7
  int64 timestamp = 5;         // unix ms
  MessageContent payload = 6;
  ServerMetadata server_meta = 7;
}
```

## Development Phases
1. **Phase 1** (2-3w): 1:1 text + offline delivery + read receipts
2. **Phase 2** (2w): Group chat + member management
3. **Phase 3** (2w): Edit/delete/reactions + server search
4. **Phase 4** (2w): Media transfer + WebRTC calls
5. **Phase 5** (2w): K8s deployment + load testing
6. **Phase 6** (optional): Secret chat (1:1 E2EE)

## Phase 1 Status — COMPLETE
All P0 and P1 issues fixed. 1:1 text messaging, offline delivery, read receipts working end-to-end.

## Phase 2 Status — COMPLETE
Group chat + member management fully implemented and E2E tested.

### What Works (Phase 1 + Phase 2)
- Proto schemas (Envelope with oneof: message, ack, delivery_ack, read_receipt, edit, delete, typing, presence, group_event)
- Common crate (UUIDv7 IDs including GroupId, config, crypto, errors, time, redis_keys — 39 tests)
- Auth flow (OTP + JWT via Ed25519 with HKDF key derivation) functional end-to-end
- WebSocket connect with JWT auth, bounded channels (1000), ping/pong keepalive
- Message routing: validates conversation + membership, routes to all members, sequence numbers via Redis INCR
- DELIVERY_ACK/READ_RECEIPT routed to original sender, last_read_seq updated
- API Gateway: JWT auth middleware, user profile, group CRUD (10 endpoints), real conversation routes (ScyllaDB)
- Group service: full lifecycle with role-based permissions (Owner/Admin/Member), invite system, rate limiting
- Presence tracking in Redis with Pub/Sub fan-out
- Docker infra: all volumes use local .data/ bind mounts
- PG migrations: 005_create_groups.sql (groups, group_members, group_invites)
- 66 passing unit tests, clippy clean, fmt clean
- E2E tested: register -> login -> create group -> add members -> list conversations

### Known Issues (to fix in Phase 3)
1. `user_conversations` deletion has race condition (last_message_at changes between query and delete)
2. `add_member` + `member_count` increment not in same PG transaction
3. No user existence validation when adding group members

## Phase 3 Status — IN PROGRESS
Branch: `feat/phase3-edit-delete-reactions-search`
See: `docs/phase3-implementation-notes.md`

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
| api-gateway | 8080 | HTTP |
| connection-server | 8081 | WebSocket |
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
- `group-service`, `media-service`, `push-service`, `search-service` — empty stubs (Phase 2+)

### Database Migrations
Schemas are in `server/migrations/` (canonical source of truth):
- PostgreSQL: `server/migrations/pg/001_create_users.sql` through `004_create_contact_hashes.sql`
- ScyllaDB: `server/migrations/scylla/001_create_keyspace.cql`, `002_create_tables.cql`
- Legacy copy: `server/crates/message-router/schema/messages.cql` (kept in sync)
- TODO: Add `sqlx migrate` for PostgreSQL, CQL scripts runner for ScyllaDB

## Agent Teams Structure
When using Claude Code Agent Teams, spawn teammates per domain:
- **proto-engineer**: Proto schemas in `proto/` — buf lint/generate
- **backend-core**: `common/`, `connection-server/`, `message-router/` — core messaging pipeline
- **backend-api**: `api-gateway/`, `auth-service/` — REST API + auth
- **infra-engineer**: `k8s/`, `scripts/`, Docker Compose — infrastructure

For Phase 2+, additional teams:
- **team-group**: Group chat + channels (`group-service/`)
- **team-media**: Media upload + WebRTC signaling (`media-service/`, `push-service/`)
- **team-mobile**: KMP shared + Android + iOS (`mobile/`)
- **team-infra**: K8s manifests + monitoring (`k8s/`)

## Git Convention
- Branch: `feat/`, `fix/`, `refactor/`, `docs/`
- Commit: conventional commits (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`)
- PR per feature, squash merge

## Error Handling
Use `thiserror` for library errors, `anyhow` for application errors.
All services return structured errors with trace_id for distributed tracing.

## Testing Strategy
- Unit tests: `#[cfg(test)]` modules in each file
- Integration tests: `server/tests/integration/`
- Load tests: k6 scripts in `scripts/`
- Mobile: KMP shared tests + platform-specific UI tests

## IMPORTANT Rules
- NEVER use `unwrap()` in production code. Use `?` operator or explicit error handling.
- NEVER use UUIDv4. Always UUIDv7 via `Uuid::now_v7()`.
- ALL public APIs must have OpenAPI docs via `utoipa`.
- ALL database operations must be async.
- Protobuf is the ONLY wire format. No JSON for real-time messages.
- Run `cargo clippy` and `cargo fmt` before every commit.
