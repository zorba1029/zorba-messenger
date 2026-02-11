# API Gateway — Implementation Notes

## What Was Built
- **main.rs**: Tokio async main, Axum router with CORS/Trace/Timeout middleware
- **routes/auth.rs**: 3 stub routes (register, verify, refresh) — return "not initialized" error
- **routes/mod.rs**: Router composition with /api/v1 nesting
- **middleware/auth.rs**: JWT auth middleware (skip /auth/*, /swagger-ui/*, /health) — defined but NOT applied
- **health.rs**: GET /health (liveness), GET /ready (mock readiness)
- **openapi.rs**: Swagger UI at /swagger-ui, OpenAPI spec at /api-docs/openapi.json
- 0 tests

## Critical Issues (P0)

### 1. Auth Middleware Not Applied
**File**: `main.rs`
The `auth_middleware` function in middleware/auth.rs is defined but never added to the router's middleware stack.
**Fix**: Add `.layer(middleware::from_fn(auth_middleware))` to the router.

### 2. No App State
No shared state struct (DB pools, Redis connection, service instances). Handlers can't access any services.
**Fix**: Create AppState with PgPool, Redis, AuthService, etc. Pass via `.with_state(app_state)`.

### 3. Missing Routes (12 of 15+)
Only 3 auth stubs exist. Missing:
- GET/PUT /api/v1/users/me
- GET /api/v1/conversations
- POST /api/v1/conversations (create 1:1)
- GET /api/v1/conversations/:id/messages
- GET /ws (WebSocket upgrade)
- All group, media, search routes (can defer)

### 4. Auth Stubs Non-Functional
All 3 auth routes return `AppError::Internal("auth service not initialized")`. No actual service delegation.
**Fix**: Wire to AuthService via app state.

## Moderate Issues

### 5. No Rate Limiting
CLAUDE.md spec requires rate limiting (100 req/min). Not implemented.

### 6. Readiness Endpoint is Mock
/ready returns hardcoded "ok" — doesn't actually check DB/Redis/Kafka connectivity.

### 7. JWT Validation Not Implemented
Auth middleware extracts Bearer token but has `TODO` for actual JWT validation.

### 8. No OpenAPI Endpoint Docs
Swagger UI infrastructure exists but no endpoints are documented with `#[utoipa::path]`.

## TODOs
- [ ] P0: Apply auth middleware to router
- [ ] P0: Create AppState with DB pools and service instances
- [ ] P0: Wire auth routes to AuthService
- [ ] P0: Add conversation routes (list, create, message history)
- [ ] P0: Add user profile routes (GET/PUT /users/me)
- [ ] P0: Add WebSocket upgrade route (/ws)
- [ ] P1: Implement JWT validation in auth middleware
- [ ] P1: Add rate limiting middleware
- [ ] P1: Implement real readiness checks
- [ ] P2: Add utoipa annotations to all endpoints
- [ ] P2: Add integration tests
