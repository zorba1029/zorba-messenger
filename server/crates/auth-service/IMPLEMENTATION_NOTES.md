# Auth Service — Implementation Notes

## What Was Built
- **jwt.rs**: EdDSA (Ed25519) JWT creation + validation. Claims: sub, iat, exp, device_id. 4 tests
- **otp.rs**: 6-digit OTP generation, Redis storage with 5min TTL, rate limit 5/phone/hour, dev mode "123456". 3 tests
- **db.rs**: PostgreSQL operations (create_or_get_user, upsert_device, store/validate/rotate refresh tokens). 2 tests
- **service.rs**: AuthService business logic (register, verify, refresh flows)
- **routes.rs**: Axum HTTP route handlers
- **models.rs**: Request/Response types
- 9 unit tests total, all passing

## Critical Issues (P0)

### 1. Weak Ed25519 Key Derivation
**File**: `jwt.rs:122-128`
Raw string bytes copied to 32-byte key array with zero-padding. No KDF (HKDF, PBKDF2).
**Fix**: Use HKDF to derive Ed25519 key from secret, or require pre-generated base64-encoded Ed25519 keys in config.

### 2. Access Token TTL Wrong
**File**: `../common/src/config.rs:94`
Default is 3600s (1 hour). Spec requires 900s (15 minutes).
**Fix**: Change `default_access_token_ttl()` to return 900.

## Security Concerns
- OTP comparison uses regular string equality (`==`), not constant-time comparison — timing attack risk
- Phone validation is minimal (only checks `+` prefix, no E.164 format check)
- No SQL migration files — schema must be manually created
- contact_hashes table operations not implemented (contact sync incomplete)

## TODOs
- [ ] P0: Fix Ed25519 key derivation (use HKDF or pre-generated keys)
- [ ] P0: Fix access token TTL default (3600 -> 900)
- [ ] P1: Use constant-time comparison for OTP validation
- [ ] P1: Create SQL migration files (sqlx migrate)
- [ ] P1: Add E.164 phone number validation
- [ ] P2: Implement contact_hashes CRUD for contact sync
- [ ] P2: Add integration tests with real PostgreSQL/Redis
