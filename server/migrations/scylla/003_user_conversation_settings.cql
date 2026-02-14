USE messenger;

-- Per-user conversation settings (pin, archive)
-- Partitioned by user_id for efficient "get all my settings" queries.
-- Pin/mute state is per-user, NOT per-conversation.
-- muted_until stays in conversation_members (already exists there).
CREATE TABLE IF NOT EXISTS user_conversation_settings (
    user_id         UUID,
    conversation_id UUID,
    is_pinned       BOOLEAN,
    pinned_at       TIMESTAMP,
    is_archived     BOOLEAN,
    archived_at     TIMESTAMP,
    PRIMARY KEY (user_id, conversation_id)
);
