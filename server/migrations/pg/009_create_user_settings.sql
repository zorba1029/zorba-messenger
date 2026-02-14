-- User settings — synced across all devices
CREATE TABLE IF NOT EXISTS user_settings (
    user_id              UUID PRIMARY KEY REFERENCES users(id),
    theme                VARCHAR(10) NOT NULL DEFAULT 'system',
    language             VARCHAR(10) NOT NULL DEFAULT 'en',
    notification_sound   BOOLEAN NOT NULL DEFAULT TRUE,
    notification_preview BOOLEAN NOT NULL DEFAULT TRUE,
    send_read_receipts   BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
