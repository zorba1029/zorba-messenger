-- Users table
-- Phone numbers are NEVER stored — only SHA-256 hash for privacy
CREATE TABLE IF NOT EXISTS users (
    id              UUID PRIMARY KEY,           -- UUIDv7
    phone_hash      VARCHAR(64) NOT NULL UNIQUE, -- SHA-256(phone_number)
    display_name    VARCHAR(100),
    avatar_url      TEXT,
    status_message  VARCHAR(200),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at    TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_users_phone_hash ON users (phone_hash);
