# Auth Service — Implementation Notes

## What Was Built

### Phase 1-4: Phone + OTP Authentication
- **jwt.rs**: EdDSA (Ed25519) JWT creation + validation. Claims: sub, iat, exp, device_id. HKDF-SHA256 key derivation (salt: `messenger-ed25519-jwt`, info: `jwt-signing-key`). 4 tests
- **otp.rs**: 6-digit OTP generation, Redis storage with 5min TTL, rate limit 5/phone/hour, dev mode "123456". Constant-time comparison via `subtle::ConstantTimeEq` with length guard. 3 tests
- **db.rs**: PostgreSQL operations (create_or_get_user, upsert_device, store/validate/rotate refresh tokens). 2 tests
- **service.rs**: AuthService business logic (register, verify, refresh flows)
- **routes.rs**: Axum HTTP route handlers delegated from api-gateway
- **models.rs**: Request/Response types (User, Device, RefreshToken structs)
- Library crate — used as dependency by api-gateway and connection-server

### Phase 5+: Email/Nickname + Password Login
- **password.rs** (NEW): Argon2id hash/verify (OWASP 2024 params: m=19456, t=2, p=1), password validation (8-128 chars), nickname validation (3-30, lowercase+digits+underscore, no leading/trailing underscore), timing-safe dummy verify for user enumeration prevention. 12 tests
- **db.rs** (MODIFIED): Added `hash_email()` (SHA-256 normalized), `complete_registration()` (with email_masked), `find_user_by_email_hash()`, `find_user_by_nickname()`, `get_password_hash()`, `is_nickname_available()`, `mask_phone()`, `mask_email()`. Modified `create_or_get_user` to return `CreateOrGetUserResult` with `registration_complete` flag + stores phone_masked. 4 new tests (email hash normalization x2, mask_phone, mask_email)
- **models.rs** (MODIFIED): Added `registration_complete: bool` to `VerifyResponse`. New types: `LoginRequest`, `CompleteRegistrationRequest`, `CompleteRegistrationResponse`, `CheckNicknameRequest`, `CheckNicknameResponse`
- **service.rs** (MODIFIED): Added `login()` (email/nickname detection by '@', rate limiting via Redis, timing-safe Argon2 verify), `complete_registration()`, `check_nickname()`. Modified `verify()` to return `registration_complete`
- **routes.rs** (MODIFIED): New public routes `POST /auth/login`, `POST /auth/check-nickname`
- **Migration 007**: `server/migrations/pg/007_add_password_auth.sql` — adds email_hash, password_hash, nickname, registration_complete columns to users table with partial unique indexes
- **Migration 008**: `server/migrations/pg/008_add_masked_contact.sql` — adds phone_masked, email_masked columns to users table for display-safe identity
- 23 unit tests total (9 original + 12 password/nickname + 2 phone/email masking)

## Design Decisions
- Phone numbers stored as SHA-256 hash only (never plain text)
- Email addresses stored as SHA-256 hash only (never plain text)
- Ed25519 chosen over RS256 for faster signing and smaller tokens
- Refresh tokens use rotation: old token invalidated when new one issued
- Dev mode always accepts OTP "123456" (no SMS provider needed)
- HKDF-SHA256 derives Ed25519 signing key from config secret (not raw bytes)
- **Argon2id** with OWASP 2024 params (m=19456 KiB, t=2, p=1) for password hashing
- **Timing-safe login**: dummy Argon2id verify on user-not-found prevents user enumeration
- **Nickname separate from display_name**: nickname is unique login identifier (strict format), display_name is freeform (shown in UI)
- **Registration gating**: `registration_complete=false` prevents app access until nickname+password are set after initial OTP
- **Rate limiting**: 10 failed login attempts per hour per identifier via Redis (`login_attempts:{identifier}`)
- **Email/nickname detection**: presence of `@` determines which lookup to use

## Auth Flows
```
# Flow 1: Phone + OTP (primary registration)
POST /auth/register { phone_number } → Redis OTP
POST /auth/verify { phone_number, otp } → JWT + registration_complete flag
POST /auth/complete-registration { nickname, password, email? } → (protected) sets up password login

# Flow 2: Email/Nickname + Password (returning users)
POST /auth/login { identifier, password } → JWT tokens

# Flow 3: Nickname Check
POST /auth/check-nickname { nickname } → { available: bool }
```

## Resolved Issues
- [x] P0: Ed25519 key derivation — HKDF-SHA256 with proper salt and info parameters
- [x] P0: Access token TTL — default 900s (15 min)
- [x] P1: OTP timing-safe comparison — `subtle::ConstantTimeEq` with length guard
- [x] P1: SQL migrations through 008 (007 password auth + 008 masked contact)
- [x] P1: Argon2id password hashing with OWASP 2024 recommended parameters
- [x] P1: User enumeration prevention via timing-safe dummy verify

## Remaining TODOs
- [ ] P1: Add E.164 phone number validation (currently only checks `+` prefix)
- [ ] P2: Implement contact_hashes CRUD for contact sync
- [ ] P2: Add integration tests with real PostgreSQL/Redis
- [ ] P2: SMS provider integration (Twilio or equivalent) for production OTP delivery

## Test Coverage
- 23 tests:
  - jwt.rs: 4 tests (token creation, validation, expiry, claims extraction)
  - otp.rs: 3 tests (generation, dev mode, rate limiting logic)
  - db.rs: 4 tests (user creation, device upsert, email hash normalization x2, mask_phone, mask_email)
  - password.rs: 12 tests (hash/verify, password validation, nickname validation, dummy verify)
