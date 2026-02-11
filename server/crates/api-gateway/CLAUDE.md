# server/crates/api-gateway/ — HTTP API Gateway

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
