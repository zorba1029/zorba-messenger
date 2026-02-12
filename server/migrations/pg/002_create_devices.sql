-- Devices table (one user can have multiple devices)
CREATE TABLE IF NOT EXISTS devices (
    id              UUID PRIMARY KEY,           -- UUIDv7
    user_id         UUID NOT NULL REFERENCES users(id),
    device_name     VARCHAR(100),
    platform        VARCHAR(20),                -- 'android', 'ios', 'web'
    push_token      TEXT,                       -- FCM/APNs token
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_active_at  TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_devices_user_id ON devices (user_id);
