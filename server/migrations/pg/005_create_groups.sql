-- Phase 2: Group chat tables

CREATE TABLE groups (
    id              UUID PRIMARY KEY,
    conversation_id UUID NOT NULL UNIQUE,
    name            VARCHAR(100) NOT NULL,
    description     TEXT,
    avatar_url      TEXT,
    owner_id        UUID NOT NULL REFERENCES users(id),
    settings        JSONB NOT NULL DEFAULT '{}',
    member_count    INT NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE group_members (
    group_id    UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    user_id     UUID NOT NULL REFERENCES users(id),
    role        VARCHAR(10) NOT NULL DEFAULT 'member',
    joined_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    invited_by  UUID REFERENCES users(id),
    PRIMARY KEY (group_id, user_id)
);

CREATE INDEX idx_group_members_user ON group_members(user_id);

CREATE TABLE group_invites (
    id          UUID PRIMARY KEY,
    group_id    UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    code        VARCHAR(20) NOT NULL UNIQUE,
    created_by  UUID NOT NULL REFERENCES users(id),
    max_uses    INT,
    use_count   INT DEFAULT 0,
    expires_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
