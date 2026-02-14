# server/ — Rust Backend Workspace

## Purpose
All backend services as a Cargo workspace. Each service is a separate crate under `crates/`.

## Commands
```bash
cargo build --workspace                    # Build all
cargo test --workspace                     # Test all
cargo clippy --workspace -- -D warnings    # Lint all
cargo fmt --all -- --check                 # Format check
cargo run --bin api-gateway                # Run specific service
cargo run --bin connection-server
cargo run --bin message-router
cargo run --bin presence-server            # Run presence server (port 9093)
RUST_LOG=debug cargo run --bin api-gateway # With debug logging
```

## Workspace Layout
```toml
# server/Cargo.toml
[workspace]
resolver = "2"
members = [
  "crates/common",
  "crates/api-gateway",
  "crates/connection-server",
  "crates/message-router",
  "crates/presence-service",
  "crates/group-service",
  "crates/media-service",
  "crates/auth-service",
  "crates/push-service",
  "crates/search-service",
]

[workspace.dependencies]
tokio = { version = "1", features = ["full"] }
axum = { version = "0.8" }
serde = { version = "1", features = ["derive"] }
uuid = { version = "1", features = ["v7", "serde"] }
prost = "0.13"
scylla = "0.14"
sqlx = { version = "0.8", features = ["postgres", "runtime-tokio", "uuid"] }
redis = { version = "0.27", features = ["tokio-comp"] }
rdkafka = { version = "0.36", features = ["cmake-build"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }
thiserror = "2"
anyhow = "1"
config = "0.14"
tower = "0.5"
tower-http = { version = "0.6", features = ["cors", "trace", "timeout"] }
utoipa = { version = "5", features = ["axum_extras"] }
```

## Shared Crate (`crates/common`) — MUST USE
ALL crates depend on `common`. It provides:
- `id::MessageId`, `id::UserId`, `id::ConversationId` (UUIDv7 newtypes)
- `config::AppConfig` (environment-aware config loading)
- `error::AppError` (unified error type with trace_id)
- `proto::*` (generated Protobuf types)

## Inter-Service Communication
```
Client ←WebSocket→ ConnectionServer ←Kafka→ MessageRouter → ScyllaDB
                        │                                  → PushService (FCM/APNs)
                        └→ PresenceServer (Redis)  [standalone binary on port 9093]
                             ↑ HTTP calls from connection-server (online/offline/heartbeat)
                             ↑ Redis Pub/Sub for presence fan-out (read by connection-server)

Client ←HTTP/REST→ APIGateway → AuthService (PostgreSQL)   [library, linked into api-gateway]
                              → GroupService (PostgreSQL + ScyllaDB)
                              → MediaService (MinIO/S3)
                              → SearchService (ScyllaDB)
```
Note: auth-service is a **library crate**, compiled into api-gateway.
presence-service is both a **library and binary** — runs as `presence-server` on port 9093. Connection-server calls it via HTTP for write operations (online/offline/heartbeat) and reads presence updates via Redis Pub/Sub directly.

## Server ID (`server_id`)
Each connection-server instance has a unique `server_id` used for Kafka topic routing.
- In K8s: set from pod name (`HOSTNAME` env var)
- In local dev: set via config (e.g., `"local-1"`)
- Used to create per-instance Kafka topic: `messages.outbound.{server_id}`
- MessageRouter looks up user's server_id in Redis to know where to route

## Configuration
Use `config` crate with layered config:
1. `config/default.toml` — defaults
2. `config/{environment}.toml` — environment overrides (local/staging/prod)
3. Environment variables — `APP__DATABASE__URL` etc.

```rust
// Example config structure
#[derive(Debug, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,      // host, port
    pub database: DatabaseConfig,  // scylla_hosts, pg_url
    pub redis: RedisConfig,        // url
    pub kafka: KafkaConfig,        // brokers, topics
    pub storage: StorageConfig,    // minio/s3 endpoint
    pub auth: AuthConfig,          // jwt_secret, token_ttl
    pub presence: PresenceConfig,  // url, port (standalone presence server)
}
```

## Error Handling Pattern
```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("unauthorized")]
    Unauthorized,
    #[error("validation: {0}")]
    Validation(String),
    #[error("internal: {0}")]
    Internal(#[from] anyhow::Error),
}

impl IntoResponse for AppError { /* ... axum response conversion */ }
```

## Logging & Tracing
- Use `tracing` crate (NOT `log`)
- Structured JSON logging in production
- trace_id propagated across services via headers
- `RUST_LOG=messenger=debug,tower_http=debug` for dev

## Proto → Rust Code Flow
1. Edit `.proto` files in `proto/messenger/v1/`
2. Run: `cd proto && buf generate`
3. Output lands in: `server/crates/common/src/gen/messenger.v1.rs`
4. `common/build.rs` runs `prost-build` to compile `.proto` → Rust
5. `common/src/lib.rs` re-exports as `pub mod proto`
6. All crates access proto types via: `use common::proto::*`

## Adding a New API Endpoint
1. Define request/response in `.proto` files (if new wire types needed)
2. Add handler function in the appropriate service crate (e.g., `auth-service/src/routes.rs`)
3. Add route in `api-gateway/src/routes.rs` → `Router::new().route(...)`
4. Wire the handler to AppState (ensure it has access to needed DB pools/services)
5. Add `#[utoipa::path]` annotation for OpenAPI docs
6. Add unit test in the service crate's `#[cfg(test)]` module

## Database Migrations
Migration files live in `server/migrations/` (canonical source of truth):
```
migrations/
├── pg/
│   ├── 001_create_users.sql
│   ├── 002_create_devices.sql
│   ├── 003_create_refresh_tokens.sql
│   ├── 004_create_contact_hashes.sql
│   ├── 005_create_groups.sql
│   ├── 006_create_media.sql
│   ├── 007_add_password_auth.sql
│   └── 008_add_masked_contact.sql
└── scylla/
    ├── 001_create_keyspace.cql
    └── 002_create_tables.cql
```

Apply manually for now:
```bash
# PostgreSQL
docker exec -i postgres psql -U messenger -d messenger < server/migrations/pg/001_create_users.sql
docker exec -i postgres psql -U messenger -d messenger < server/migrations/pg/002_create_devices.sql
# ... etc.

# ScyllaDB
docker exec -i scylladb cqlsh < server/migrations/scylla/001_create_keyspace.cql
docker exec -i scylladb cqlsh < server/migrations/scylla/002_create_tables.cql
```

## Docker Build
Multi-stage Dockerfile per service:
```dockerfile
FROM rust:latest AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --bin api-gateway

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/api-gateway /usr/local/bin/
CMD ["api-gateway"]
```

## IMPORTANT Rules
- NEVER use `unwrap()` or `expect()` in non-test code
- NEVER use `tokio::spawn` without proper error propagation (use `JoinSet`)
- ALL public endpoints need `utoipa` OpenAPI annotations
- ALL DB queries must use prepared statements (never string interpolation)
- Connection pools: use connection pooling for ALL external services
- Graceful shutdown: handle SIGTERM, drain WebSocket connections
