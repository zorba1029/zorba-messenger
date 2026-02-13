# server/crates/auth-service/ — Authentication & User Management

## Current Status: 100% — Phone+OTP + Email/Nickname+Password Login
- OTP generation, storage in Redis, and verification works
- **Timing-safe OTP comparison** using `subtle::ConstantTimeEq` with length guard
- JWT token creation and validation works (EdDSA / Ed25519)
- Ed25519 key derived via HKDF-SHA256 (salt: `messenger-ed25519-jwt`, info: `jwt-signing-key`)
- Access token TTL defaults to 900s (15 min)
- **Password login**: email/nickname + password via Argon2id (OWASP 2024 params)
- **Registration completion**: nickname + password + optional email after OTP verification
- **Nickname availability check**: real-time validation endpoint
- **Rate limiting**: 10 failed login attempts per hour per identifier (Redis)
- **Phone/email masking**: `mask_phone()`, `mask_email()` for display-safe identity (e.g., `+1***7890`, `t***@example.com`)
- SQL migration files at `server/migrations/pg/` (001-008)
- No `contact_hashes` implementation yet (P2)
- Library crate (no `main.rs`) — used as dependency by api-gateway and connection-server
- **23 unit tests** (OTP, JWT, password hash/verify, nickname validation, email hash, phone/email masking)

### What Exists
- `lib.rs`: Module declarations, re-exports AuthService
- `otp.rs`: OTP generation (6-digit), Redis storage with TTL, constant-time verification
- `jwt.rs`: EdDSA token creation/validation, Claims struct, HKDF key derivation
- `password.rs`: Argon2id hash/verify (m=19456, t=2, p=1), password validation (8-128 chars), nickname validation (3-30, lowercase+digits+underscore), timing-safe dummy verify
- `routes.rs`: register, verify, refresh, login, check-nickname handlers (Axum handlers with State)
- `models.rs`: User, Device, VerifyResponse (with registration_complete), LoginRequest, CompleteRegistrationRequest/Response, CheckNicknameRequest/Response
- `db.rs`: User CRUD, device upsert, refresh token rotation, email/nickname lookup, complete_registration (with email_masked), nickname availability check, mask_phone, mask_email
- `service.rs`: AuthService with register, verify, refresh, login, complete_registration, check_nickname methods

## Purpose
Multi-method authentication (phone+OTP, email+password, nickname+password), JWT token management, user registration, profile CRUD. Uses PostgreSQL + Redis.

## Auth Flows
```
# Flow 1: Phone + OTP (primary registration method)
1. POST /auth/register { phone_number }
   → Generate 6-digit OTP → Store in Redis with 5min TTL
   → In dev, OTP is always "123456"

2. POST /auth/verify { phone_number, otp_code }
   → Validate OTP from Redis
   → Create user in PostgreSQL (if new) or find existing
   → Return { access_token, refresh_token, registration_complete }

3. POST /auth/complete-registration { nickname, password, email?, display_name? }
   → (Protected, requires JWT from step 2)
   → Validate nickname (3-30 chars, lowercase+digits+underscore)
   → Hash password with Argon2id, hash email with SHA-256
   → Set registration_complete = TRUE

# Flow 2: Email/Nickname + Password (returning users)
1. POST /auth/login { identifier, password }
   → Detect email vs nickname by '@' presence
   → Lookup user by email_hash or nickname
   → Verify password with Argon2id (timing-safe dummy on miss)
   → Rate limit: 10 attempts/hour per identifier (Redis)
   → Return { access_token, refresh_token }

# Flow 3: Check Nickname
POST /auth/check-nickname { nickname }
   → Validate format + check availability
   → Return { available: bool }

# Token Refresh (all flows)
POST /auth/refresh { refresh_token }
   → Validate + rotate refresh token → Issue new token pair
```

## JWT Structure
```json
{
  "sub": "user_id (UUIDv7)",
  "iat": 1234567890,
  "exp": 1234568790,
  "device_id": "device_uuid"
}
```
- Algorithm: EdDSA (Ed25519) — faster than RS256, smaller tokens
- Access token TTL: 15 minutes
- Refresh token TTL: 30 days, single-use (rotation)

## PostgreSQL Schema
```sql
CREATE TABLE users (
    id                    UUID PRIMARY KEY,  -- UUIDv7
    phone_hash            VARCHAR(64) NOT NULL UNIQUE,  -- SHA-256(phone)
    display_name          VARCHAR(100),
    avatar_url            TEXT,
    status_message        VARCHAR(200),
    email_hash            VARCHAR(64) UNIQUE,     -- SHA-256(lowercase email), nullable
    password_hash         TEXT,                     -- Argon2id PHC string, nullable
    nickname              VARCHAR(30) UNIQUE,       -- login identifier, nullable
    registration_complete BOOLEAN NOT NULL DEFAULT FALSE,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at          TIMESTAMPTZ
);

CREATE TABLE devices (
    id          UUID PRIMARY KEY,  -- UUIDv7
    user_id     UUID NOT NULL REFERENCES users(id),
    device_name VARCHAR(100),
    platform    VARCHAR(20),  -- 'android', 'ios', 'web'
    push_token  TEXT,         -- FCM/APNs token
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_active_at TIMESTAMPTZ
);

CREATE TABLE refresh_tokens (
    id          UUID PRIMARY KEY,
    user_id     UUID NOT NULL REFERENCES users(id),
    device_id   UUID NOT NULL REFERENCES devices(id),
    token_hash  VARCHAR(64) NOT NULL UNIQUE,  -- SHA-256(token)
    expires_at  TIMESTAMPTZ NOT NULL,
    revoked     BOOLEAN DEFAULT FALSE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE contact_hashes (
    phone_hash  VARCHAR(64) NOT NULL,
    user_id     UUID NOT NULL REFERENCES users(id),
    PRIMARY KEY (phone_hash)
);
```

## Password Security
- **Argon2id** with OWASP 2024 params: m=19456 KiB, t=2 iterations, p=1 parallelism
- **Timing-safe login**: dummy Argon2id verify on user-not-found to prevent enumeration
- **Email stored as SHA-256 hash** — server never stores raw email addresses
- **Password hash never returned** in any API response
- **Rate limiting**: 10 failed login attempts per hour per identifier (Redis key: `login_attempts:{identifier}`)

## Nickname Rules
- 3-30 characters
- Lowercase letters, digits, underscores only (`[a-z0-9_]`)
- Cannot start or end with underscore
- Must be unique (PostgreSQL UNIQUE constraint)
- Separate from `display_name` (freeform, shown in UI)

## Contact Sync
Client hashes all contacts (SHA-256(phone_number)) → sends batch to server.
Server looks up which hashes exist → returns matching user_ids.
Privacy: server never sees raw phone numbers.

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
axum = { workspace = true }
sqlx = { workspace = true }
redis = { workspace = true }
jsonwebtoken = "9"
ed25519-dalek = "2"
argon2 = "0.5"   # password hashing (Argon2id)
sha2 = "0.10"
rand = "0.8"
subtle = "2"     # constant-time comparison
chrono = "0.4"
```

## IMPORTANT
- Phone numbers are NEVER stored in plain text — only SHA-256 hash
- Email addresses are NEVER stored in plain text — only SHA-256 hash
- Refresh tokens use rotation: old token invalidated when new one issued
- Rate limit OTP requests: max 5 per phone per hour
- Rate limit login attempts: max 10 per identifier per hour
- In dev, OTP is always "123456" (no SMS send)
- `registration_complete` gates app access — users must set nickname + password after first OTP verify
