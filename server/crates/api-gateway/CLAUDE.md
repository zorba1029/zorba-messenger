# server/crates/api-gateway/ — HTTP API Gateway

## Current Status: 25% — Stubs Only
- Auth middleware is **defined** but **never applied** to the router (P0)
- No `AppState` struct — handlers cannot access DB pools or services (P0)
- Only 3 of 15+ planned routes exist, and all return stub errors (P0)
- No rate limiting middleware wired
- No OpenAPI/Swagger UI
- Binary crate (has `main.rs`) — runs on port 8080

### What Exists
- `main.rs`: Axum server setup with basic CORS + tracing middleware
- `routes.rs`: 3 auth routes (register, verify, refresh) — forwarding to auth-service
- `middleware.rs`: JWT auth middleware function (defined but not `.layer()`'d onto router)

### Must Fix Before Phase 2
1. Wire auth middleware onto the router (skip for `/auth/*` and `/health`)
2. Create `AppState` with PostgreSQL pool, Redis connection, service handles
3. Add remaining Phase 1 routes: `GET /users/me`, `GET/POST /conversations`, `GET /conversations/:id/messages`, `GET /ws` (WebSocket upgrade)
4. Pass `AppState` to all handlers via `.with_state()`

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
POST   /api/v1/auth/register        → auth-service
POST   /api/v1/auth/login           → auth-service
POST   /api/v1/auth/refresh         → auth-service
GET    /api/v1/users/me             → user profile
PUT    /api/v1/users/me             → update profile
POST   /api/v1/users/me/avatar      → media-service
GET    /api/v1/conversations        → list conversations
POST   /api/v1/conversations        → create 1:1 conversation
GET    /api/v1/conversations/:id/messages?before=&limit= → message history
POST   /api/v1/groups               → group-service
PUT    /api/v1/groups/:id           → group-service
POST   /api/v1/groups/:id/members   → group-service
POST   /api/v1/media/upload         → media-service (presigned URL)
GET    /api/v1/search?q=            → search-service
GET    /ws                          → WebSocket upgrade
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
