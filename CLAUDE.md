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

## Agent Teams Structure
When using Claude Code Agent Teams, spawn teammates per domain:
- **team-gateway**: API Gateway + Auth
- **team-messaging**: Connection Server + Message Router
- **team-storage**: ScyllaDB schemas + Kafka consumers
- **team-presence**: Presence + Typing indicators
- **team-group**: Group chat + Channels
- **team-media**: Media upload + WebRTC signaling
- **team-mobile**: KMP shared + Android + iOS
- **team-infra**: K8s manifests + Docker + CI/CD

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
