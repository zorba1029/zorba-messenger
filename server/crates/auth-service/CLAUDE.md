# server/crates/auth-service/ — Authentication & User Management

## Current Status: 75% — Functional But Security Flaws
- OTP generation, storage in Redis, and verification works
- JWT token creation and validation works (EdDSA / Ed25519)
- **BUG**: Ed25519 key derived from raw string bytes — no KDF applied (P0, use HKDF or pre-generated key pair)
- **BUG**: Access token TTL defaults to 3600s (1 hour) — should be 900s (15 min) (P0)
- OTP comparison is not timing-safe — use constant-time compare (P1)
- SQL migration files now at `server/migrations/pg/` (001-004)
- No `contact_hashes` implementation yet (P2)
- Library crate (no `main.rs`) — used as a dependency by api-gateway

### What Exists
- `lib.rs`: AuthService struct with PostgreSQL pool + Redis + JWT keys
- `otp.rs`: OTP generation (6-digit), Redis storage with TTL, verification
- `jwt.rs`: EdDSA token creation/validation, Claims struct
- `routes.rs`: register, verify, refresh handlers (Axum handlers)
- `models.rs`: User, Device, RefreshToken structs

### Must Fix Before Phase 2
1. Use HKDF or load pre-generated Ed25519 key pair (not raw string bytes)
2. Change access token TTL default to 900s
3. Use constant-time comparison for OTP verification

## Purpose
Phone-number-based OTP authentication, JWT token management, user profile CRUD. Uses PostgreSQL.

## Auth Flow
```
1. POST /auth/register { phone_number }
   → Generate 6-digit OTP → Send via SMS (Twilio/mock in dev)
   → Store OTP in Redis with 5min TTL

2. POST /auth/verify { phone_number, otp_code }
   → Validate OTP from Redis
   → Create user in PostgreSQL (if new) or find existing
   → Return { access_token (15min), refresh_token (30d) }

3. POST /auth/refresh { refresh_token }
   → Validate refresh token
   → Issue new access_token + refresh_token (rotation)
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
    id          UUID PRIMARY KEY,  -- UUIDv7
    phone_hash  VARCHAR(64) NOT NULL UNIQUE,  -- SHA-256(phone) for lookup
    display_name VARCHAR(100),
    avatar_url   TEXT,
    status_message VARCHAR(200),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at TIMESTAMPTZ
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

-- Contact sync: hash-based lookup
CREATE TABLE contact_hashes (
    phone_hash  VARCHAR(64) NOT NULL,
    user_id     UUID NOT NULL REFERENCES users(id),
    PRIMARY KEY (phone_hash)
);
```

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
argon2 = "0.5"   # for refresh token hashing
sha2 = "0.10"
rand = "0.8"
```

## IMPORTANT
- Phone numbers are NEVER stored in plain text — only SHA-256 hash
- Refresh tokens use rotation: old token invalidated when new one issued
- Rate limit OTP requests: max 5 per phone per hour
- In dev, OTP is always "123456" (no SMS send)
