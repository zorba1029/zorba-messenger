-- Contacts table — stores user's contact list with optional custom display names and blocking
CREATE TABLE IF NOT EXISTS contacts (
    user_id       UUID NOT NULL REFERENCES users(id),
    contact_id    UUID NOT NULL REFERENCES users(id),
    display_name  VARCHAR(100),
    is_blocked    BOOLEAN NOT NULL DEFAULT FALSE,
    blocked_at    TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, contact_id),
    CHECK (user_id != contact_id)
);

CREATE INDEX IF NOT EXISTS idx_contacts_user_id ON contacts(user_id);
CREATE INDEX IF NOT EXISTS idx_contacts_blocked ON contacts(user_id, is_blocked) WHERE is_blocked = TRUE;
