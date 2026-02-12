# server/crates/group-service/ — Group Chat Management

## Current Status: 100% — Phase 2 + Phase 3 P0 Fixes Complete
- Full group lifecycle: create, get, update, delete, with role-based permissions
- Member management: add (with user existence validation), remove, leave, role change
- Invite system: create invite codes, join via invite, expiry + max uses
- Dual-write: PostgreSQL (metadata) + ScyllaDB (conversation_members, user_conversations)
- Atomic add_member + member_count increment via PG transaction
- Rate limiting: max 10 group creations per user per day (Redis)
- 18 unit tests (models, error mapping, invite code generation)
- Library crate — used as dependency by api-gateway

## Purpose
Group creation, member management, roles/permissions, group metadata. Uses PostgreSQL for group metadata + ScyllaDB for group messages (via message-router).

## Group Features
- Create group (name, avatar, description)
- Add/remove members
- Role-based permissions: Owner → Admin → Member
- Invite links (optional, with expiry)
- Group settings: who can send, who can add members, who can edit info
- Max members: 1000 (configurable)
- Leave group, transfer ownership

## PostgreSQL Schema
```sql
CREATE TABLE groups (
    id              UUID PRIMARY KEY,  -- UUIDv7
    conversation_id UUID NOT NULL UNIQUE,  -- maps to ScyllaDB conversation
    name            VARCHAR(100) NOT NULL,
    description     TEXT,
    avatar_url      TEXT,
    owner_id        UUID NOT NULL REFERENCES users(id),
    settings        JSONB NOT NULL DEFAULT '{}',
    member_count    INT NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Settings JSONB example:
-- {
--   "who_can_send": "all" | "admins_only",
--   "who_can_add_members": "all" | "admins_only",
--   "who_can_edit_info": "all" | "admins_only",
--   "join_approval_required": false,
--   "max_members": 1000
-- }

CREATE TABLE group_members (
    group_id    UUID NOT NULL REFERENCES groups(id),
    user_id     UUID NOT NULL REFERENCES users(id),
    role        VARCHAR(10) NOT NULL DEFAULT 'member',  -- 'owner', 'admin', 'member'
    joined_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    invited_by  UUID REFERENCES users(id),
    PRIMARY KEY (group_id, user_id)
);

CREATE TABLE group_invites (
    id          UUID PRIMARY KEY,
    group_id    UUID NOT NULL REFERENCES groups(id),
    code        VARCHAR(20) NOT NULL UNIQUE,
    created_by  UUID NOT NULL REFERENCES users(id),
    max_uses    INT,
    use_count   INT DEFAULT 0,
    expires_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

## API Endpoints (via api-gateway)
```
POST   /api/v1/groups                    → create group
GET    /api/v1/groups/:id                → get group info
PUT    /api/v1/groups/:id                → update group info (admin+)
DELETE /api/v1/groups/:id                → delete group (owner only)
GET    /api/v1/groups/:id/members        → list members
POST   /api/v1/groups/:id/members        → add members (permission check)
DELETE /api/v1/groups/:id/members/:uid   → remove member / leave
PUT    /api/v1/groups/:id/members/:uid/role → change role (owner/admin)
POST   /api/v1/groups/:id/invite         → create invite link
POST   /api/v1/groups/join/:code         → join via invite
```

## Permission Check Matrix
```
Action              | Owner | Admin | Member
--------------------|-------|-------|--------
Edit group info     | ✓     | ✓     | depends on settings
Add members         | ✓     | ✓     | depends on settings
Remove members      | ✓     | ✓ (not admin) | ✗
Promote to admin    | ✓     | ✗     | ✗
Demote admin        | ✓     | ✗     | ✗
Transfer ownership  | ✓     | ✗     | ✗
Delete group        | ✓     | ✗     | ✗
Create invite       | ✓     | ✓     | depends on settings
Send message        | ✓     | ✓     | depends on settings
```

## Group Events (published via Kafka)
When group membership changes, publish GROUP_EVENT to the conversation's Kafka topic.
This ensures all members get notified (e.g., "Alice added Bob to the group").

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
axum = { workspace = true }
sqlx = { workspace = true }
rdkafka = { workspace = true }
```

## IMPORTANT
- Group creation ALSO creates a conversation in ScyllaDB (via message-router)
- Member count is denormalized on `groups` table — update atomically
- When user leaves/removed, update both PostgreSQL AND ScyllaDB conversation_members
- Rate limit group creation: max 10 per user per day
