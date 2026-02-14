# server/crates/common/ — Shared Types & Utilities

## Current Status: 95% — Complete and Well-Tested
- All core types implemented: UUIDv7 ID newtypes, AppConfig, AppError, crypto, time utils
- 40 passing unit tests (serialization roundtrips, crypto encrypt/decrypt, ID generation, blocked_by key)
- Proto codegen via `build.rs` works — generates `messenger.v1.rs` from `.proto` files
- Missing: ScyllaDB `FromCqlVal`/`ToCqlVal` traits on ID types (deferred, using raw Uuid for now)
- Missing: sqlx `Type`/`Encode`/`Decode` traits on ID types (deferred, using raw Uuid for now)
- Library crate — depended on by ALL other crates

### What Exists
- `id.rs`: `MessageId`, `UserId`, `ConversationId`, `EventId` newtypes with `new()`, `timestamp_ms()`
- `config.rs`: `AppConfig` with layered loading (default.toml → env.toml → env vars)
- `error.rs`: `AppError` enum with `IntoResponse` for Axum
- `crypto.rs`: AES-256-GCM encrypt/decrypt helpers
- `time.rs`: Timestamp utilities (unix ms precision)
- `redis_keys.rs`: Centralized Redis key patterns for all services (10 functions, documented TTLs). Includes `blocked_by(user_id)` — SET of user IDs who blocked this user
- `gen/messenger.v1.rs`: Generated protobuf types (Envelope, MessageContent, etc.)

## Purpose
Foundation crate used by ALL other server crates. Contains types, config, errors, and generated Protobuf code.

## Module Structure
```
src/
├── lib.rs
├── id.rs          # UUIDv7 newtype wrappers
├── config.rs      # AppConfig with layered loading
├── error.rs       # AppError enum + Axum IntoResponse
├── crypto.rs      # AES-256-GCM server-side encryption helpers
├── time.rs        # Timestamp utilities (ms precision)
└── proto/         # Generated from ../../../proto/
    └── messenger.v1.rs
```

## ID System (CRITICAL)
```rust
use uuid::Uuid;
use serde::{Serialize, Deserialize};

/// Generate a new UUIDv7 (time-sortable, RFC 9562)
pub fn new_v7() -> Uuid {
    Uuid::now_v7()
}

/// Extract millisecond timestamp from UUIDv7
pub fn timestamp_ms(id: &Uuid) -> i64 {
    let (seconds, _) = id.get_timestamp()
        .expect("UUIDv7 always has timestamp")
        .to_unix();
    seconds as i64 * 1000
}

// Newtype wrappers — use these everywhere, never raw Uuid
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MessageId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UserId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConversationId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EventId(pub Uuid);

// Each implements: new(), timestamp_ms(), Display, From<Uuid>, Into<Uuid>
// Each implements: ScyllaDB FromCqlVal/ToCqlVal, sqlx Type/Encode/Decode
```

## Server-Side Encryption
```rust
// AES-256-GCM for message content at rest
pub fn encrypt(plaintext: &[u8], key: &[u8; 32]) -> Result<Vec<u8>>;
pub fn decrypt(ciphertext: &[u8], key: &[u8; 32]) -> Result<Vec<u8>>;
// key comes from config (dev) or AWS KMS (prod)
```

## Config Loading
```rust
pub fn load_config() -> Result<AppConfig> {
    let env = std::env::var("APP_ENV").unwrap_or_else(|_| "local".into());
    Config::builder()
        .add_source(File::with_name("config/default"))
        .add_source(File::with_name(&format!("config/{env}")).required(false))
        .add_source(Environment::with_prefix("APP").separator("__"))
        .build()?
        .try_deserialize()
}
```

## Dependencies
```toml
[dependencies]
uuid = { workspace = true }
serde = { workspace = true }
thiserror = { workspace = true }
anyhow = { workspace = true }
config = { workspace = true }
prost = { workspace = true }
aes-gcm = "0.10"
chrono = { version = "0.4", features = ["serde"] }
```

## Testing
Every type must have unit tests for serialization roundtrip (serde, protobuf, DB types).
