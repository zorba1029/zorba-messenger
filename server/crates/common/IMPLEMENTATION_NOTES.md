# Common Crate — Implementation Notes

## What Was Built
- **id.rs**: UUIDv7 newtypes (MessageId, UserId, ConversationId, EventId) via macro. Traits: new(), timestamp_ms(), Display, FromStr, Serialize/Deserialize, From/Into Uuid
- **config.rs**: AppConfig with layered loading (default.toml -> env-specific -> env vars). Sections: server, database, redis, kafka, auth, storage, encryption
- **error.rs**: AppError enum (NotFound, Unauthorized, Forbidden, Validation, Conflict, Internal, Database, Kafka, Redis). Implements Axum IntoResponse with trace_id
- **crypto.rs**: AES-256-GCM encrypt/decrypt with random 12-byte nonce per message. Key parsing from base64
- **time.rs**: now_ms(), to_ms(), from_ms() timestamp utilities
- **proto.rs**: Re-exports generated protobuf types
- **config/default.toml**: Local dev defaults for all services
- 29 unit tests, all passing

## Design Decisions
- `timestamp_ms()` returns `Option<i64>` (safer than spec's `i64` — handles non-v7 UUIDs)
- IntoResponse is feature-gated with `#[cfg(feature = "axum")]`
- Nonce prepended to ciphertext in encrypt() for self-contained decryption

## Known Gaps
- Missing ScyllaDB `FromCqlVal`/`ToCqlVal` traits on ID types
- Missing sqlx `Type`/`Encode`/`Decode` traits on ID types
- These are needed when DB integration is wired up

## TODOs
- [ ] Add ScyllaDB CQL traits to ID types
- [ ] Add sqlx Type/Encode/Decode traits to ID types
- [ ] Add doc comments to public API
