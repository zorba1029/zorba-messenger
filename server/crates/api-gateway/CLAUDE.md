# server/crates/api-gateway/ — HTTP API Gateway

## Current Status: 98% — Phase 5+ (Auth + User Profiles Enhancement)
- `AppState` with AuthService, GroupService, SearchService, MediaService, PushService, StorageService, Kafka producer, PG pool, ScyllaDB session
- Auth middleware validates JWT tokens and injects `UserId` into request extensions
- User profile routes: `GET/PUT /api/v1/users/me` with nickname, registration_complete, phone_masked, email_masked
- User lookup: `GET /api/v1/users/:id` returns PublicUserProfile
- User search: `GET /api/v1/users/search?q=&limit=` searches by nickname prefix (min 2 chars, max 20 results)
- Registration completion route: `POST /api/v1/auth/complete-registration` (protected, requires JWT)
- Conversation routes: ScyllaDB queries with participant profile enrichment (list, create 1:1, message history)
- Group routes: 10 endpoints (CRUD, members, roles, invites) via GroupService
- Message action routes: edit, delete, add/remove reaction — publish to Kafka for async processing
- Search route: `GET /search` delegates to SearchService
- Media routes: 3 endpoints (initiate upload, complete upload, download URL) via MediaService
- Device routes: 3 endpoints (register, list, unregister) via PushService
- Rate limiting middleware not yet wired (P2)
- Binary crate (has `main.rs`) — runs on port 9090

### What Exists
- `main.rs`: Full Axum server — connects PG + Redis + ScyllaDB + Kafka, creates all services
- `state.rs`: `AppState` with AuthService, GroupService, SearchService, MediaService, PushService, StorageService, FutureProducer, PgPool, ScyllaDB Session
- `middleware/auth.rs`: JWT validation via `from_fn_with_state`, skips `/api/v1/auth/*` paths, injects `UserId`
- `routes/users.rs`: GET/PUT `/users/me` (with phone_masked, email_masked), GET `/users/:id` (PublicUserProfile), GET `/users/search` (nickname prefix), POST `/auth/complete-registration` — PostgreSQL queries + AuthService
- `routes/conversations.rs`: ScyllaDB-backed conversation CRUD + message history + participant profile enrichment (ScyllaDB members → PG batch fetch)
- `routes/groups.rs`: 10 group management endpoints via GroupService
- `routes/messages.rs`: 4 message action endpoints (edit, delete, reaction add/remove) via Kafka
- `routes/search.rs`: Search endpoint via SearchService
- `routes/auth.rs`: Delegation comment (auth wired from auth-service in main.rs)
- `health.rs`: `/health` and `/ready` endpoints
- `openapi.rs`: Swagger UI at `/swagger-ui`

### Remaining
1. Rate limiting middleware
2. OpenAPI annotations on all endpoints

## Purpose
HTTP REST entry point for all non-realtime operations. Handles authentication, routing to internal services, rate limiting, and OpenAPI documentation.

## Responsibilities
- JWT token validation and user context extraction
- REST endpoints for: auth, user profile, group management, media upload, search
- WebSocket upgrade → forwards to connection-server (or reverse proxy handles this)
- Rate limiting (tower middleware)
- CORS handling
- OpenAPI/Swagger UI (`/swagger-ui`)

## Tech
- `axum` 0.8 — HTTP framework
- `tower` + `tower-http` — middleware stack
- `utoipa` + `utoipa-swagger-ui` — OpenAPI docs
- `jsonwebtoken` — JWT validation
- `axum-extra` — typed headers, cookie support

## Route Structure
```
# Auth (public)
POST   /api/v1/auth/register                                → auth-service
POST   /api/v1/auth/login                                   → auth-service (email/nickname + password)
POST   /api/v1/auth/verify                                  → auth-service
POST   /api/v1/auth/refresh                                 → auth-service
POST   /api/v1/auth/check-nickname                          → auth-service (nickname availability)

# User (protected)
GET    /api/v1/users/me                                     → user profile (incl. nickname, registration_complete, phone_masked, email_masked)
PUT    /api/v1/users/me                                     → update profile
GET    /api/v1/users/search?q=&limit=                       → search users by nickname prefix (min 2 chars, max 20)
GET    /api/v1/users/:id                                    → public user profile by ID
POST   /api/v1/auth/complete-registration                   → set nickname + password + email (protected)

# Conversations (protected)
GET    /api/v1/conversations                                → list conversations with participant profiles (ScyllaDB + PG)
POST   /api/v1/conversations                                → create 1:1 conversation
GET    /api/v1/conversations/:id/messages?before=&limit=    → message history

# Groups (protected)
POST   /api/v1/groups                                       → create group
GET    /api/v1/groups/:id                                   → get group
PUT    /api/v1/groups/:id                                   → update group (admin+)
DELETE /api/v1/groups/:id                                   → delete group (owner)
GET    /api/v1/groups/:id/members                           → list members
POST   /api/v1/groups/:id/members                           → add members
DELETE /api/v1/groups/:id/members/:uid                      → remove member
PUT    /api/v1/groups/:id/members/:uid/role                 → change role
POST   /api/v1/groups/:id/invite                            → create invite
POST   /api/v1/groups/join/:code                            → join via invite

# Message Actions (protected, async via Kafka)
PUT    /api/v1/conversations/:id/messages/:msg_id           → edit message
DELETE /api/v1/conversations/:id/messages/:msg_id           → delete message
POST   /api/v1/conversations/:id/messages/:msg_id/reactions → add reaction
DELETE /api/v1/conversations/:id/messages/:msg_id/reactions/:emoji → remove reaction

# Search (protected)
GET    /api/v1/search?q=&conversation_id=&before_seq=&limit= → search messages

# Media (protected)
POST   /api/v1/media/upload                                 → initiate upload (presigned URL)
POST   /api/v1/media/upload/:upload_id/complete              → complete upload
GET    /api/v1/media/:media_id/download                      → get download URL

# Devices (protected)
POST   /api/v1/devices                                       → register device
GET    /api/v1/devices                                       → list devices
DELETE /api/v1/devices/:device_id                             → unregister device
```

## Middleware Stack (order matters)
```rust
let app = Router::new()
    .merge(auth_routes())
    .merge(user_routes())
    .merge(conversation_routes())
    .merge(group_routes())
    .merge(media_routes())
    .merge(search_routes())
    .merge(ws_routes())
    .layer(CorsLayer::permissive())           // CORS
    .layer(TraceLayer::new_for_http())        // Request tracing
    .layer(TimeoutLayer::new(Duration::from_secs(30))) // Timeout
    .layer(middleware::from_fn(auth_middleware))         // JWT auth
    .layer(RateLimitLayer::new(100, Duration::from_secs(60))) // Rate limit
    .with_state(app_state);
```

## Auth Middleware
```rust
// Extract JWT from Authorization: Bearer <token>
// Validate signature and expiry
// Inject UserId into request extensions
// Skip auth for: /api/v1/auth/*, /swagger-ui/*, /health
```

## Health & Readiness
```
GET /health   → 200 OK (liveness)
GET /ready    → checks DB + Redis + Kafka connectivity (readiness)
```

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
axum = { workspace = true }
tower = { workspace = true }
tower-http = { workspace = true }
utoipa = { workspace = true }
jsonwebtoken = "9"
```
