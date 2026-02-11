# Zorba Messenger

Production-scale messaging platform inspired by KakaoTalk, Telegram, and WhatsApp. Designed for 100M users, built incrementally.

## Architecture

```
Client ←─WebSocket─→ Connection Server ←─Kafka─→ Message Router → ScyllaDB
                                                                 → Redis (presence)
Client ←─HTTP/REST─→ API Gateway → Auth Service (PostgreSQL)
                                 → Presence Service (Redis)
```

### Tech Stack

| Layer | Technology |
|-------|-----------|
| Server | Rust (Tokio + Axum) |
| Wire Format | Protobuf (prost) |
| Message Store | ScyllaDB |
| User DB | PostgreSQL |
| Cache / Presence | Redis 7.x |
| Message Broker | Kafka (KRaft mode) |
| File Storage | MinIO (dev) / S3 (prod) |
| Mobile (planned) | Kotlin Multiplatform + Jetpack Compose + SwiftUI |
| Infrastructure | Kubernetes (OrbStack local / AWS prod) |

### Key Design Decisions

- **Server-side encryption** (AES-256-GCM) — not E2EE. Enables search, moderation, link previews
- **UUIDv7** for all entity IDs — time-sortable, RFC 9562
- **Protobuf** for all real-time wire messages — not JSON
- **Sequence numbers** per conversation — server-assigned, the only ordering guarantee
- **Delta sync** for offline reconnection — based on last known sequence

## Project Structure

```
zorba-messenger/
├── proto/                          # Protobuf schemas (shared across server + mobile)
│   └── messenger/v1/               # 8 .proto files
├── server/                         # Rust workspace
│   ├── crates/common/              # Shared types, UUIDv7, config, errors, crypto
│   ├── crates/api-gateway/         # HTTP REST + Swagger UI
│   ├── crates/auth-service/        # Phone OTP + EdDSA JWT
│   ├── crates/connection-server/   # WebSocket gateway + Kafka
│   ├── crates/message-router/      # Message processing + ScyllaDB persistence
│   ├── crates/presence-service/    # Online status + typing indicators
│   ├── crates/group-service/       # (Phase 2)
│   ├── crates/media-service/       # (Phase 4)
│   ├── crates/push-service/        # (Phase 4)
│   └── crates/search-service/      # (Phase 3)
├── scripts/                        # setup-local.sh, seed-data.sh
├── k8s/                            # Kubernetes manifests (Kustomize)
├── mobile/                         # (planned) KMP + Android + iOS
└── docs/                           # Architecture docs
```

## Prerequisites

- **Rust** (1.75+) — `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- **Docker** (or OrbStack) — for local infrastructure
- **buf** — `brew install bufbuild/buf/buf` (protobuf tooling)
- **protoc** — `brew install protobuf` (protobuf compiler)

## Quick Start

```bash
# 1. Start infrastructure (PostgreSQL, ScyllaDB, Redis, Kafka, MinIO)
docker compose -f docker-compose.dev.yml up -d

# 2. Generate protobuf code
cd proto && buf generate && cd ..

# 3. Build the workspace
cd server && cargo build --workspace

# 4. Run a service
cd server && cargo run --bin api-gateway
```

Or use the setup script:

```bash
./scripts/setup-local.sh    # checks prereqs, starts infra, builds everything
./scripts/seed-data.sh      # creates test users (Alice, Bob, Charlie)
```

## Build Commands

```bash
# Build
cd server && cargo build --workspace

# Test (38 tests)
cd server && cargo test --workspace

# Lint (0 warnings required)
cd server && cargo clippy --workspace -- -D warnings

# Format check
cd server && cargo fmt --all -- --check

# Generate protobuf
cd proto && buf generate

# Run individual services
cd server && cargo run --bin api-gateway
cd server && cargo run --bin connection-server
cd server && cargo run --bin message-router
```

## Services

| Service | Port | Description |
|---------|------|-------------|
| API Gateway | 8080 | REST API + Swagger UI (`/swagger-ui`) |
| Connection Server | 8081 | WebSocket gateway for real-time messaging |
| Message Router | — | Kafka consumer, message persistence + routing |
| Presence Service | — | Library crate, used by connection-server |
| Auth Service | — | Library crate, used by api-gateway |

## Infrastructure (Docker Compose)

| Service | Port | Description |
|---------|------|-------------|
| PostgreSQL | 5432 | User database (messenger/messenger/devpassword) |
| ScyllaDB | 9042 | Message store |
| Redis | 6379 | Presence, typing, OTP, sequence counters |
| Kafka | 9092 | Message broker (KRaft mode, no ZooKeeper) |
| MinIO | 9000/9001 | Object storage (S3-compatible) |

## Message Flow

```
1. Client connects via WebSocket to Connection Server
2. Client sends Protobuf Envelope (type=SEND) with message content
3. Connection Server → Kafka (messages.inbound)
4. Message Router consumes from Kafka:
   a. Assigns sequence number (Redis INCR)
   b. Encrypts content (AES-256-GCM)
   c. Persists to ScyllaDB
   d. Routes to recipient:
      - Online → Kafka (messages.outbound.{server_id}) → Connection Server → WebSocket
      - Offline → offline_queue (30-day TTL) + push notification
5. Recipient sends DELIVERY_ACK → READ_RECEIPT
```

## Message Lifecycle

```
PENDING → SENT (✓) → DELIVERED (✓✓) → READ (blue ✓)
    ↓         ↓           ↓                ↓
  FAILED   (retry)    EDITED (N times)  DELETED (for me/all)
                                        EXPIRED (ephemeral)
```

## Development Phases

| Phase | Scope | Status |
|-------|-------|--------|
| **Phase 1** | 1:1 text + offline delivery + read receipts | In progress |
| Phase 2 | Group chat + member management | Planned |
| Phase 3 | Edit/delete/reactions + server search | Planned |
| Phase 4 | Media transfer + WebRTC calls | Planned |
| Phase 5 | K8s deployment + load testing | Planned |
| Phase 6 | Secret chat (1:1 E2EE) | Optional |

## Contributing

- Branch naming: `feat/`, `fix/`, `refactor/`, `docs/`
- Commits: conventional commits (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`)
- PR per feature, squash merge
- Run `cargo clippy` and `cargo fmt` before every commit
- Never use `unwrap()` in production code
- All IDs must be UUIDv7

## License

Private repository.
