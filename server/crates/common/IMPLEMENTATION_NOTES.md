# Common Crate — Implementation Notes

## What Was Built
- **id.rs**: UUIDv7 newtypes (MessageId, UserId, ConversationId, EventId, GroupId) via macro. Traits: new(), timestamp_ms(), Display, FromStr, Serialize/Deserialize, From/Into Uuid, Default
- **config.rs**: AppConfig with layered loading (default.toml -> env-specific -> env vars). Sections: server, database, redis, kafka, auth, storage, encryption
- **error.rs**: AppError enum (NotFound, Unauthorized, Forbidden, Validation, Conflict, Internal, Database, Kafka, Redis). Implements Axum IntoResponse with trace_id, status_code(), and error_type() helpers
- **crypto.rs**: AES-256-GCM encrypt/decrypt with random 12-byte nonce per message. Key parsing from base64 via `parse_key_from_base64()`
- **time.rs**: now_ms(), to_ms(), from_ms() timestamp utilities
- **proto.rs**: Re-exports generated protobuf types
- **redis_keys.rs**: 11 centralized Redis key functions with documented TTLs (presence, user_server, last_seen, typing, typing_scan, typing_rate, otp, otp_rate_limit, conversation_seq, group_create_rate, blocked_by)
- **gen/**: Generated protobuf Rust code (919 lines) from 8 `.proto` files
- **config/default.toml**: Local dev defaults for all services
- 40 unit tests, all passing

## Design Decisions
- `timestamp_ms()` returns `Option<i64>` (safer than spec's `i64` — handles non-v7 UUIDs)
- IntoResponse is feature-gated with `#[cfg(feature = "axum")]`
- Nonce prepended to ciphertext in encrypt() for self-contained decryption
- GroupId added in Phase 2 alongside the original 4 ID types
- Redis key functions accept typed IDs (&UserId, &ConversationId) for type safety
- All key functions include doc comments with type, format, and TTL information

## Resolved Issues (Phases 1-4)
- [x] GroupId newtype added (Phase 2) for group-service
- [x] redis_keys.rs centralized all Redis key patterns (11 functions, documented TTLs) — no more inline format strings across crates
- [x] group_create_rate key added for rate limiting group creation
- [x] blocked_by key added (v0.5.0) — SET of user IDs who blocked this user, used by message-router for O(1) SISMEMBER check

## Remaining TODOs
- [ ] P2: Add ScyllaDB CQL traits (FromCqlVal/ToCqlVal) to ID types — currently using raw `Uuid` for DB operations
- [ ] P2: Add sqlx Type/Encode/Decode traits to ID types — currently using raw `Uuid` for DB operations
- [ ] P2: Add doc comments to all public API items

## Test Coverage
- 40 tests across 6 modules:
  - id.rs: 7 tests (creation, display, from_str, serde roundtrip, uuid conversion, all types, time-sortable)
  - redis_keys.rs: 11 tests (one per key function incl. blocked_by, verifies format)
  - time.rs: 5 tests (now_ms, to_ms, from_ms, roundtrip, edge cases)
  - error.rs: 5 tests (status codes, error types, IntoResponse behavior)
  - crypto.rs: 10 tests (encrypt/decrypt roundtrip, different sizes, key parsing)
  - config.rs: 2 tests (default loading, environment override)
