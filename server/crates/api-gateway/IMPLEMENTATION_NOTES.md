# API Gateway — Implementation Notes

## What Was Built
- **main.rs**: Full Axum server on port 9090 — connects PostgreSQL, Redis, ScyllaDB, Kafka; initializes AuthService, GroupService, SearchService, MediaService, PushService, StorageService; creates AppState; applies CORS/Trace/Timeout middleware
- **state.rs**: AppState struct holding AuthService, GroupService, SearchService, MediaService, PushService, StorageService, FutureProducer (Kafka), PgPool, ScyllaDB Session, Redis ConnectionManager
- **middleware/auth.rs**: JWT auth middleware via `from_fn_with_state` — validates Bearer tokens, extracts UserId into request extensions, skips auth for /auth/*, /swagger-ui/*, /health
- **routes/auth.rs**: Auth routes delegated to AuthService (register, verify, refresh, login, check-nickname)
- **routes/users.rs**: GET/PUT `/api/v1/users/me` (incl. nickname, registration_complete), POST `/api/v1/auth/complete-registration` (protected, sets nickname+password+email via AuthService)
- **routes/conversations.rs**: Real ScyllaDB-backed conversation CRUD + message history with pagination (before_seq cursor)
- **routes/groups.rs**: 10 group management endpoints via GroupService (create, get, update, delete, list members, add members, remove member, change role, create invite, join via invite)
- **routes/messages.rs**: 4 message action endpoints (edit, delete, add reaction, remove reaction) — publishes envelopes to Kafka for async processing by message-router
- **routes/search.rs**: GET `/api/v1/search` — delegates to SearchService with conversation_id, query, before_seq, limit params
- **routes/media.rs**: 3 media endpoints (initiate upload, complete upload, download URL) via MediaService
- **routes/devices.rs**: 3 device endpoints (register, list, unregister) via PushService
- **routes/conversation_settings.rs**: Pin (max 5, 409 if exceeded), mute (muted_until in conversation_members), archive (user_conversation_settings ScyllaDB table)
- **routes/contacts.rs**: Contact CRUD + block/unblock. Block writes to PG contacts table + Redis `blocked_by:{user_id}` SET. Unblock removes from both
- **routes/users.rs** (EXTENDED): `GET/PUT /users/me/settings` — upsert to PG user_settings table, validates theme values (system/light/dark)
- **routes/conversations.rs** (EXTENDED): `ConversationSummary` now includes `last_sequence`, `last_read_seq`, `muted_until`, `unread_count`, `is_pinned`, `pinned_at`, `is_archived`. Three-pass query: user_conversations → conversations+members → user_conversation_settings. `POST /conversations/{id}/read` updates last_read_seq. `DELETE /conversations/{id}` removes from 4 ScyllaDB tables for ALL members + real-time Kafka GROUP_EVENT notification to online members
- **health.rs**: GET `/health` (liveness) and GET `/ready` (readiness)
- **openapi.rs**: Swagger UI at `/swagger-ui`, OpenAPI spec at `/api-docs/openapi.json`
- Binary crate — runs on port 9090

## Design Decisions
- AppState wraps all services in Arc for cheap cloning into handlers
- Auth middleware uses `from_fn_with_state` (not global layer) for selective route protection
- Message actions (edit, delete, reaction) are async — gateway publishes to Kafka and returns 202 Accepted; actual processing happens in message-router
- Conversation routes query ScyllaDB directly (not through a service layer) for read-heavy operations
- Group routes delegate entirely to GroupService for consistency with dual-write pattern

## Resolved Issues (Phases 1-5)
- [x] P0: Auth middleware applied — layered via `from_fn_with_state` on protected routes
- [x] P0: AppState created — holds all service instances, DB pools, Kafka producer
- [x] P0: Auth routes wired to AuthService — register, verify, refresh all functional
- [x] P0: Conversation routes implemented — list conversations, create 1:1, message history with pagination
- [x] P0: User profile routes implemented — GET/PUT /users/me with PostgreSQL
- [x] P1: JWT validation fully implemented in auth middleware — validates signature and expiry
- [x] Group routes implemented (Phase 2) — 10 endpoints for full group lifecycle
- [x] Message action routes implemented (Phase 3) — edit, delete, add/remove reaction via Kafka
- [x] Search route implemented (Phase 3) — delegates to SearchService
- [x] Media routes implemented (Phase 4) — presigned URL upload flow
- [x] Device routes implemented (Phase 4) — register, list, unregister
- [x] Conversation settings routes implemented (v0.5.0) — pin, mute, archive, mark-read
- [x] Contact routes implemented (v0.5.0) — CRUD + block/unblock with Redis enforcement
- [x] User settings routes implemented (v0.5.0) — GET/PUT preferences
- [x] Conversation deletion implemented (v0.5.0) — multi-table ScyllaDB cleanup + real-time Kafka notification
- [x] ConversationSummary enriched (v0.5.0) — unread_count, pin/mute/archive state from server

## Remaining TODOs
- [ ] P1: Rate limiting middleware (tower RateLimitLayer, 100 req/min per user)
- [ ] P1: Real readiness checks — /ready should verify PostgreSQL, Redis, ScyllaDB, Kafka connectivity
- [ ] P2: Add utoipa/OpenAPI annotations to all endpoints
- [ ] P2: Integration tests
- [ ] P2: WebSocket upgrade route (/ws) — currently clients connect directly to connection-server on port 9091

## Test Coverage
- 0 unit tests (handlers depend on full service stack)
- All routes tested via manual HTTP requests and E2E flows
