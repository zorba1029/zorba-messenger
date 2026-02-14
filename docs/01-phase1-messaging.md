# Phase 1 — 1:1 Text Messaging + Offline Delivery + Read Receipts

## Status: COMPLETE

## What Was Built

### Proto Schemas (`proto/messenger/v1/`)
- Envelope with oneof payload (SEND, ACK, DELIVERY_ACK, READ_RECEIPT, TYPING, PRESENCE, SYNC)
- MessageContent, ServerMetadata, PresenceUpdate, TypingIndicator
- Auth protos (OTP flow, JWT refresh)
- EventType enum covering all message lifecycle states

### Common Crate (`server/crates/common/`)
- UUIDv7 newtype wrappers: `MessageId`, `UserId`, `ConversationId`, `EventId`
- `AppConfig` with layered loading (default.toml → env.toml → env vars)
- `AppError` enum with Axum `IntoResponse`
- AES-256-GCM server-side encryption helpers
- Centralized Redis key patterns (9 functions)
- 39 unit tests

### Auth Service (`server/crates/auth-service/`)
- OTP-based registration and login (phone number)
- JWT access tokens (Ed25519, HKDF-SHA256 key derivation, 15 min TTL)
- Refresh token rotation via PostgreSQL
- Timing-safe OTP comparison using `subtle::ConstantTimeEq`
- 9 unit tests

### Connection Server (`server/crates/connection-server/`)
- WebSocket accept + JWT auth on connect (first Text frame)
- DashMap<UserId, BoundedSender> for connection registry
- Kafka producer (messages.inbound) + consumer (messages.outbound.{server_id})
- Bounded channels (1000) with backpressure via try_send
- Ping/Pong keepalive with dead connection detection (AtomicBool)
- Presence publish to Redis on connect/disconnect
- Subscribes to `presence:updates` Redis Pub/Sub for fan-out

### Message Router (`server/crates/message-router/`)
- Kafka consumer for `messages.inbound`
- SEND: validate conversation + membership, assign sequence, encrypt, persist, route
- DELIVERY_ACK: route to original sender (double check mark)
- READ_RECEIPT: update `last_read_seq`, route to sender (blue check)
- Server-side AES-256-GCM encryption before ScyllaDB storage
- Atomic sequence number assignment via Redis INCR

### Presence Service (`server/crates/presence-service/`)
- Online/offline tracking in Redis
- Pub/Sub fan-out for presence updates

### API Gateway (`server/crates/api-gateway/`)
- JWT auth middleware
- User profile routes (GET/PUT /users/me)
- Conversation stubs
- Health + readiness endpoints
- Swagger UI

### Infrastructure
- Docker Compose for local dev (PostgreSQL, ScyllaDB, Redis, Kafka, MinIO)
- PostgreSQL migrations: users, devices, refresh_tokens, contact_hashes
- ScyllaDB migrations: keyspace, conversations, messages, offline_queue

## Key Commits
- `062f42e` — feat: implement Phase 1 backend
- `14f195e` — fix: resolve all P0 bugs blocking Phase 2
- `b182fb5` — fix: resolve all P1 issues

## Test Results
47 tests passing (38 common + 9 auth), clippy clean, fmt clean
