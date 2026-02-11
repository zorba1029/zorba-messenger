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
                                                          → PresenceService (Redis)
                                                          → PushService (FCM/APNs)
Client ←HTTP/REST→ APIGateway → AuthService (PostgreSQL)
                              → GroupService (PostgreSQL + ScyllaDB)
                              → MediaService (MinIO/S3)
                              → SearchService (ScyllaDB)
```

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

## Docker Build
Multi-stage Dockerfile per service:
```dockerfile
FROM rust:1.84-slim AS builder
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
