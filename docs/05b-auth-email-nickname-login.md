# Auth Enhancement — Email/Nickname + Password Login

## Branch: `feat/auth-email-nickname-login`

## Overview
Adds a second authentication method: email/nickname + password login alongside the existing phone+OTP flow. New users register via phone+OTP, then complete registration by setting a nickname, password, and optional email. Returning users can then log in with either phone+OTP or email/nickname+password.

## New API Endpoints

| Endpoint | Auth | Description |
|----------|------|-------------|
| `POST /api/v1/auth/login` | Public | Login with email/nickname + password |
| `POST /api/v1/auth/check-nickname` | Public | Check nickname availability |
| `POST /api/v1/auth/complete-registration` | Protected (JWT) | Set nickname + password + email after OTP |

### Modified Endpoints
- `POST /api/v1/auth/verify` — response adds `registration_complete: bool`
- `GET /api/v1/users/me` — response adds `nickname: Option<String>`, `registration_complete: bool`

## Auth Flows

### Flow 1: Phone + OTP (primary registration)
```
POST /auth/register { phone_number }
  → Redis stores 6-digit OTP (dev mode: always "123456")

POST /auth/verify { phone_number, otp_code }
  → Returns { access_token, refresh_token, registration_complete }
  → If new user: registration_complete = false

POST /auth/complete-registration { nickname, password, email?, display_name? }
  → (Requires JWT from verify step)
  → Validates nickname format + uniqueness
  → Hashes password (Argon2id), hashes email (SHA-256)
  → Sets registration_complete = true
```

### Flow 2: Email/Nickname + Password (returning users)
```
POST /auth/login { identifier, password }
  → Detects email vs nickname by '@' presence
  → Looks up user by email_hash or nickname
  → Verifies password (Argon2id)
  → Rate limited: 10 attempts/hour per identifier
  → Returns { access_token, refresh_token }
```

### Flow 3: Nickname Check
```
POST /auth/check-nickname { nickname }
  → Validates format + checks DB availability
  → Returns { available: bool }
```

## Database Migration (007_add_password_auth.sql)

```sql
ALTER TABLE users ADD COLUMN email_hash VARCHAR(64) UNIQUE;
ALTER TABLE users ADD COLUMN password_hash TEXT;
ALTER TABLE users ADD COLUMN nickname VARCHAR(30) UNIQUE;
ALTER TABLE users ADD COLUMN registration_complete BOOLEAN NOT NULL DEFAULT FALSE;

-- Partial unique indexes (NULL values are not unique-checked)
CREATE UNIQUE INDEX idx_users_email_hash ON users (email_hash) WHERE email_hash IS NOT NULL;
CREATE UNIQUE INDEX idx_users_nickname ON users (nickname) WHERE nickname IS NOT NULL;

-- Backfill existing users as registration-complete
UPDATE users SET registration_complete = TRUE WHERE display_name IS NOT NULL;
```

## Security Design

### Password Hashing
- **Argon2id** with OWASP 2024 recommended parameters: m=19456 KiB, t=2 iterations, p=1 parallelism
- Password stored as PHC string format (self-describing, includes salt)

### Timing-Safe Login
- On user-not-found: performs dummy Argon2id verify to prevent timing-based user enumeration
- All code paths take approximately the same time regardless of whether user exists

### Rate Limiting
- 10 failed login attempts per hour per identifier
- Tracked via Redis key `login_attempts:{identifier}` with 1-hour TTL
- Returns 429 Too Many Requests when exceeded

### Email Privacy
- Email stored as SHA-256 hash — server never stores raw email addresses
- Normalized before hashing: `lowercase(trim(email))`
- Used only for login lookup, never displayed

### Nickname Rules
- 3-30 characters, lowercase letters + digits + underscores only
- Cannot start or end with underscore
- Must be unique (PostgreSQL UNIQUE constraint with partial index)
- Separate from `display_name` (freeform, shown in UI)

## Files Changed

### Server (Rust)
| File | Type | Description |
|------|------|-------------|
| `server/migrations/pg/007_add_password_auth.sql` | NEW | Schema migration |
| `server/crates/auth-service/src/password.rs` | NEW | Argon2id hash/verify + validation (12 tests) |
| `server/crates/auth-service/src/lib.rs` | MODIFY | Added `pub mod password` |
| `server/crates/auth-service/src/models.rs` | MODIFY | New request/response types, VerifyResponse updated |
| `server/crates/auth-service/src/db.rs` | MODIFY | Email/nickname lookup, complete_registration (2 new tests) |
| `server/crates/auth-service/src/service.rs` | MODIFY | login(), complete_registration(), check_nickname() |
| `server/crates/auth-service/src/routes.rs` | MODIFY | /auth/login, /auth/check-nickname routes |
| `server/crates/api-gateway/src/routes/users.rs` | MODIFY | complete-registration route, UserProfile update |

### Web Client (React)
| File | Type | Description |
|------|------|-------------|
| `web-client/src/lib/api.js` | MODIFY | login(), completeRegistration(), checkNickname() |
| `web-client/src/stores/authStore.js` | MODIFY | Handle registration_complete, needsRegistration state |
| `web-client/src/components/LoginScreen.jsx` | REWRITE | Dual login modes + registration completion form |

## Web Client Login UX

### LoginScreen Steps
1. **`phone`** (default) — Phone number input + "Send OTP" button. Toggle to "Sign in with password" at bottom.
2. **`otp`** — OTP verification code input (6 digits)
3. **`password-login`** — Email/nickname + password fields. Toggle to "Sign in with phone" at bottom.
4. **`complete-registration`** — Shown after first OTP verify for new users:
   - Nickname input with real-time availability check (debounced 500ms, green/red indicator)
   - Password + confirm password (min 8 chars, visibility toggle)
   - Email (optional, for login)
   - Display name (optional, defaults to nickname)

## Test Results
- 105 passing tests total (93 existing + 12 new password/nickname tests)
- `cargo build --workspace` clean
- `cargo clippy --workspace -- -D warnings` clean
- `cargo fmt --all -- --check` clean

## E2E Testing Checklist
1. Register new user: phone → OTP → complete registration (nickname + password + email) → app loads
2. Log out → sign in with nickname + password → app loads
3. Log out → sign in with email + password → app loads
4. Existing phone-only user → OTP login → skips registration step (already complete)
5. Duplicate nickname → 409 error displayed
6. Wrong password → error displayed, rate limit after 10 attempts
7. Nickname availability check → real-time green/red feedback
8. Send messages between two users → real-time via WebSocket
