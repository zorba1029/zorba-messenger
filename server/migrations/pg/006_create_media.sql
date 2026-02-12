-- Media uploads table
CREATE TABLE IF NOT EXISTS media_uploads (
    id                UUID PRIMARY KEY,
    user_id           UUID NOT NULL REFERENCES users(id),
    conversation_id   UUID,
    filename          VARCHAR(255) NOT NULL,
    mime_type         VARCHAR(100) NOT NULL,
    size_bytes        BIGINT NOT NULL,
    storage_key       TEXT NOT NULL,
    thumbnail_key     TEXT,
    status            VARCHAR(20) NOT NULL DEFAULT 'pending',
    width             INT,
    height            INT,
    duration_seconds  INT,
    metadata          JSONB NOT NULL DEFAULT '{}',
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at      TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_media_uploads_user ON media_uploads(user_id);
CREATE INDEX IF NOT EXISTS idx_media_uploads_status ON media_uploads(status) WHERE status = 'pending';
