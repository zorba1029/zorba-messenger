# Auth Service — Implementation Notes

## What Was Built
- **jwt.rs**: EdDSA (Ed25519) JWT creation + validation. Claims: sub, iat, exp, device_id. HKDF-SHA256 key derivation (salt: `messenger-ed25519-jwt`, info: `jwt-signing-key`). 4 tests
- **otp.rs**: 6-digit OTP generation, Redis storage with 5min TTL, rate limit 5/phone/hour, dev mode "123456". Constant-time comparison via `subtle::ConstantTimeEq` with length guard. 3 tests
- **db.rs**: PostgreSQL operations (create_or_get_user, upsert_device, store/validate/rotate refresh tokens). 2 tests
- **service.rs**: AuthService business logic (register, verify, refresh flows)
- **routes.rs**: Axum HTTP route handlers delegated from api-gateway
- **models.rs**: Request/Response types (User, Device, RefreshToken structs)
- 9 unit tests total, all passing
- Library crate — used as dependency by api-gateway and connection-server

## Design Decisions
- Phone numbers stored as SHA-256 hash only (never plain text)
- Ed25519 chosen over RS256 for faster signing and smaller tokens
- Refresh tokens use rotation: old token invalidated when new one issued
- Dev mode always accepts OTP "123456" (no SMS provider needed)
- HKDF-SHA256 derives Ed25519 signing key from config secret (not raw bytes)

## Resolved Issues (Phases 1-4)
- [x] P0: Ed25519 key derivation fixed — now uses HKDF-SHA256 with proper salt and info parameters instead of raw string bytes
- [x] P0: Access token TTL fixed — default is 900s (15 min) instead of 3600s (1 hour)
- [x] P1: OTP uses timing-safe comparison — `subtle::ConstantTimeEq` with length guard to prevent timing attacks
- [x] P1: SQL migration files exist at `server/migrations/pg/001_create_users.sql` through `004_create_contact_hashes.sql`

## Remaining TODOs
- [ ] P1: Add E.164 phone number validation (currently only checks `+` prefix)
- [ ] P2: Implement contact_hashes CRUD for contact sync (table and migration exist, operations not implemented)
- [ ] P2: Add integration tests with real PostgreSQL/Redis
- [ ] P2: SMS provider integration (Twilio or equivalent) for production OTP delivery

## Test Coverage
- 9 tests:
  - jwt.rs: 4 tests (token creation, validation, expiry, claims extraction)
  - otp.rs: 3 tests (generation, dev mode, rate limiting logic)
  - db.rs: 2 tests (user creation, device upsert logic)
