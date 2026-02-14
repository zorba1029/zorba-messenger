# 07 — Server-Side Settings, Contacts & Conversation Deletion

## Branch: `feat/server-side-settings`
## Release: v0.5.0

## Overview
Before this work, all conversation preferences (pin, mute, unread counts) were stored in Zustand memory and lost on page refresh. The web client had no contacts system and no way to block users. This enhancement adds server-side persistence for all user preferences, a full contacts system with block enforcement, and conversation deletion with real-time cross-client notification.

Also includes: full TypeScript migration of the web client and Telegram-style dark UI redesign.

---

## What Changed

### Database Migrations

#### ScyllaDB Migration 003 — `server/migrations/scylla/003_user_conversation_settings.cql`
```cql
CREATE TABLE IF NOT EXISTS user_conversation_settings (
    user_id         UUID,
    conversation_id UUID,
    is_pinned       BOOLEAN,
    pinned_at       TIMESTAMP,
    is_archived     BOOLEAN,
    archived_at     TIMESTAMP,
    PRIMARY KEY (user_id, conversation_id)
);
```
**Why a new table?** `conversation_members` is partitioned by `conversation_id` — querying "all pinned for user X" would require scanning every conversation. This table is partitioned by `user_id` for O(1) lookup of all settings.

**What stays in `conversation_members`?**
- `last_read_seq` — already exists, used by READ_RECEIPT
- `muted_until` — already exists but was never exposed; now read by `list_conversations`

#### PostgreSQL Migration 009 — `server/migrations/pg/009_create_user_settings.sql`
```sql
CREATE TABLE IF NOT EXISTS user_settings (
    user_id              UUID PRIMARY KEY REFERENCES users(id),
    theme                VARCHAR(10) NOT NULL DEFAULT 'system',
    language             VARCHAR(10) NOT NULL DEFAULT 'en',
    notification_sound   BOOLEAN NOT NULL DEFAULT TRUE,
    notification_preview BOOLEAN NOT NULL DEFAULT TRUE,
    send_read_receipts   BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

#### PostgreSQL Migration 010 — `server/migrations/pg/010_create_contacts.sql`
```sql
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
CREATE INDEX idx_contacts_user_id ON contacts(user_id);
CREATE INDEX idx_contacts_blocked ON contacts(user_id, is_blocked) WHERE is_blocked = TRUE;
```

---

### Backend — Conversation Settings

#### `server/crates/api-gateway/src/routes/conversation_settings.rs` (NEW)
Three endpoints for per-user conversation preferences:

| Endpoint | Body | Storage | Notes |
|----------|------|---------|-------|
| `PUT /conversations/{id}/pin` | `{ "pinned": bool }` | ScyllaDB `user_conversation_settings` | Max 5 pinned (returns 409 if exceeded) |
| `PUT /conversations/{id}/mute` | `{ "muted_until": unix_ms }` | ScyllaDB `conversation_members.muted_until` | 0 to unmute |
| `PUT /conversations/{id}/archive` | `{ "archived": bool }` | ScyllaDB `user_conversation_settings` | Archived convs excluded from default list |

All three verify membership via ScyllaDB `conversation_members` before updating.

#### `server/crates/api-gateway/src/routes/conversations.rs` (MODIFIED)

**ConversationSummary enrichment** — `GET /conversations` now returns additional server-side fields:
```rust
pub struct ConversationSummary {
    // existing
    pub conversation_id: String,
    pub conversation_type: i8,
    pub last_message_at: Option<i64>,
    pub participants: Vec<ParticipantInfo>,
    // NEW fields
    pub last_sequence: i64,
    pub last_read_seq: i64,
    pub muted_until: Option<i64>,
    pub unread_count: i64,      // max(0, last_sequence - last_read_seq)
    pub is_pinned: bool,
    pub pinned_at: Option<i64>,
    pub is_archived: bool,
}
```

**Query flow** (4 passes):
1. `SELECT conversation_id, last_message_at FROM user_conversations WHERE user_id = ?`
2. For each conv: `SELECT type, last_sequence FROM conversations` + `SELECT user_id, last_read_seq, muted_until FROM conversation_members`
3. `SELECT * FROM user_conversation_settings WHERE user_id = ?` (single partition read, all convs at once)
4. Batch PG profile fetch for participants via `WHERE id = ANY($1)`
5. Compute `unread_count = max(0, last_sequence - last_read_seq)`, merge pin/archive state

**Mark Read** — `POST /conversations/{id}/read`:
```json
{ "up_to_sequence": 42 }
```
Updates `conversation_members.last_read_seq` in ScyllaDB. Called by web client when a conversation is opened.

**Delete Conversation** — `DELETE /conversations/{id}`:
Removes conversation for ALL members, not just the requesting user.

Deletion steps:
1. Verify requesting user is a member
2. Collect all members from `conversation_members`
3. For each member: scan `user_conversations` to find `last_message_at` (can't skip clustering key in ScyllaDB), then delete row
4. Delete from `conversation_members`, `user_conversation_settings`, `conversations`
5. Notify other members in real-time via Kafka:
   - For each other member: look up presence `server_id` in Redis
   - Publish GROUP_EVENT/GroupDeleted envelope to `messages.outbound.{server_id}`
   - Connection-server delivers via WebSocket
   - Web client `GROUP_EVENT` handler refetches conversation list
   - Offline users see the conversation gone on next fetch

**ScyllaDB clustering key constraint**: `user_conversations` PK is `(user_id, last_message_at, conversation_id)`. You cannot query by `user_id + conversation_id` without `last_message_at`. Must scan all rows for the user and filter in code.

---

### Backend — Contacts & Block Enforcement

#### `server/crates/api-gateway/src/routes/contacts.rs` (NEW)

| Endpoint | Purpose | Storage |
|----------|---------|---------|
| `GET /contacts` | List contacts with profiles | PG JOIN contacts + users |
| `POST /contacts` | Add contact `{ "contact_id": "uuid" }` | PG INSERT |
| `DELETE /contacts/{contact_id}` | Remove contact | PG DELETE |
| `PUT /contacts/{contact_id}` | Update `{ "display_name": "..." }` | PG UPDATE |
| `PUT /contacts/{contact_id}/block` | Block/unblock `{ "blocked": bool }` | PG + Redis |

**Contact listing** joins `contacts` with `users` to return enriched profiles:
- Custom display_name (set by user) takes priority over the contact's own display_name
- Includes nickname, avatar_url, phone_masked, email_masked, is_blocked

**Block flow**:
1. PG: `INSERT ... ON CONFLICT DO UPDATE SET is_blocked = $3, blocked_at = $4`
2. Redis: `SADD blocked_by:{contact_id} {user_id}` (block) or `SREM` (unblock)
3. The `blocked_by` key stores IDs of users who blocked this person (inverted index)

**Self-protection**: Cannot add yourself as a contact or block yourself (returns 400).

#### `server/crates/message-router/src/router.rs` (MODIFIED)
SEND handler now checks `SISMEMBER blocked_by:{recipient} {sender_id}` before routing.
If the sender is in the recipient's blocked_by set, the message is silently dropped for that recipient. The sender still receives an ACK (no indication of being blocked).

#### `server/crates/common/src/redis_keys.rs` (MODIFIED)
New function + test:
```rust
pub fn blocked_by(user_id: &UserId) -> String {
    format!("blocked_by:{}", user_id.0)
}
```
Used by both api-gateway (SADD/SREM on block/unblock) and message-router (SISMEMBER on SEND).

---

### Backend — User Settings

#### `server/crates/api-gateway/src/routes/users.rs` (EXTENDED)

| Endpoint | Purpose |
|----------|---------|
| `GET /users/me/settings` | Get all preferences |
| `PUT /users/me/settings` | Partial update preferences |

Settings stored in PG `user_settings` table. GET returns defaults if no row exists. PUT uses upsert (`INSERT ... ON CONFLICT DO UPDATE`). Validates `theme` is one of: `system`, `light`, `dark`.

---

### Backend — Infrastructure Changes

#### `server/crates/api-gateway/src/state.rs`
Added `redis: redis::aio::ConnectionManager` to AppState for contact block enforcement and real-time notification Redis lookups.

#### `server/crates/api-gateway/src/main.rs`
Creates Redis ConnectionManager alongside existing PG/ScyllaDB/Kafka connections. Wires new route modules (conversation_settings, contacts) into the router.

---

### Frontend — Web Client

#### TypeScript Migration
All `.jsx`/`.js` files converted to `.tsx`/`.ts` with strict mode. New `tsconfig.json` with `@/*` path alias. New `types/` directory with `api.ts` and `ws.ts` type definitions.

#### `web-client/src/stores/conversationStore.ts` (REWRITTEN)
Replaced client-side Sets (`pinnedIds`, `mutedIds`, `unreadCounts`) with server-backed methods:
- `pinConversation(id, pinned)` — calls `PUT /conversations/{id}/pin`, optimistic update with rollback
- `muteConversation(id, mutedUntil)` — calls `PUT /conversations/{id}/mute`
- `archiveConversation(id, archived)` — calls `PUT /conversations/{id}/archive`
- `markRead(id, upToSequence)` — calls `POST /conversations/{id}/read`
- `removeConversation(id)` — calls `DELETE /conversations/{id}`, optimistic removal with rollback
- `selectConversation(id)` — auto-calls `markRead` if `unread_count > 0`
- Sorting: pinned conversations first (by `pinned_at`), then by `last_message_at`
- Unread increment: `wsStore` SEND handler updates `unread_count` directly on the conversation object

#### `web-client/src/stores/wsStore.ts` (MODIFIED)
Added `GROUP_EVENT` handler — on receipt, refetches the full conversation list. This handles real-time updates when another user deletes a shared conversation.

#### `web-client/src/stores/contactStore.ts` (NEW)
Zustand store for contacts CRUD:
- `fetchContacts()`, `addContact(id)`, `removeContact(id)`, `blockUser(id, blocked)`
- Optimistic updates with rollback on API failure

#### `web-client/src/stores/settingsStore.ts` (NEW)
Zustand store for user preferences:
- `fetchSettings()`, `updateSettings(partial)`
- Syncs `theme` with `themeStore` on fetch

#### `web-client/src/components/ConversationItem.tsx` (REWRITTEN)
Reads server-backed state from conversation object:
```tsx
const isPinned = conversation.is_pinned;
const isMuted = conversation.muted_until && conversation.muted_until > Date.now();
const unreadCount = conversation.unread_count;
```
Context menu calls `pinConversation()`, `muteConversation()`, `archiveConversation()`, `removeConversation()`.

#### `web-client/src/components/ContactsPanel.tsx` (NEW)
Contacts list accessible from UserProfileDrawer:
- Lists contacts with profiles (name, nickname, masked phone/email)
- Add contact by ID or nickname search
- Block/unblock toggle
- Remove contact

#### `web-client/src/lib/api.ts` (EXTENDED)
New typed API functions:
```typescript
// Conversation settings
markRead(conversationId, upToSequence)
pinConversation(conversationId, pinned)
muteConversation(conversationId, mutedUntil)
archiveConversation(conversationId, archived)
deleteConversation(conversationId)

// Contacts
getContacts()
addContact(contactId)
removeContact(contactId)
updateContact(contactId, displayName)
blockUser(contactId, blocked)

// User settings
getSettings()
updateSettings(partial)
```

---

## Cross-Device Sync Strategy

**Current (V1 — REST polling)**:
Each client fetches `GET /conversations` on app load and on window focus. All pin/mute/archive/unread state comes from server. Settings fetched from `GET /users/me/settings` on load.

**Future (V2)**:
Add `SETTINGS_SYNC` WebSocket event type for real-time cross-device updates when settings change on another device.

---

## Block Enforcement Architecture

```
User A blocks User B:
  1. API: PG contacts.is_blocked = true
  2. API: Redis SADD blocked_by:{B} A

User B sends message to conversation with A:
  3. message-router: SISMEMBER blocked_by:{A} B → true
  4. Skip delivery to A (silent, B still gets ACK)

User A unblocks User B:
  5. API: PG contacts.is_blocked = false
  6. API: Redis SREM blocked_by:{B} A
```

**Key design**: The Redis SET is indexed by the _blocked_ user's ID (not the blocker), so the message-router only needs one SISMEMBER per recipient. This is O(1) and doesn't slow down the hot path.

---

## Conversation Deletion Architecture

```
User Bill deletes conversation with Alice:
  1. API verifies Bill is a member
  2. Collects all members: [Bill, Alice]
  3. For each member:
     a. Scan user_conversations to find last_message_at (clustering key)
     b. DELETE from user_conversations
     c. DELETE from conversation_members
     d. DELETE from user_conversation_settings
  4. DELETE from conversations
  5. For Alice (other member):
     a. Redis: GET presence:{Alice} → server_id
     b. If online: Kafka produce GROUP_EVENT envelope → messages.outbound.{server_id}
     c. Connection-server delivers via WebSocket
     d. Alice's web client: GROUP_EVENT handler → fetchConversations()
  6. Both Bill and Alice see the conversation disappear
```

---

## Bug Fixes Included

### Black Screen on Conversation Select
**Root cause**: `useMemo(participantMap)` in `ChatView.tsx` was positioned after an early `return` statement. First render (no conversation selected) had 27 hooks, second render (conversation selected) had 28 hooks — React threw "Rendered more hooks than during the previous render" and crashed.
**Fix**: Moved `participantMap` useMemo above the early return to keep hook order stable.

### ChatHeader Hooks Violation
**Root cause**: `useAuthStore` called after `if (!conversation) return null` in `ChatHeader.tsx`.
**Fix**: Moved hook before the conditional return.

### ErrorBoundary
Added `ErrorBoundary` class component in `main.tsx` to catch and display React render errors instead of showing a blank screen. Shows error message + stack trace with a "Try Again" button.

---

## Files Created/Modified

### New Files
| File | Purpose |
|------|---------|
| `server/migrations/scylla/003_user_conversation_settings.cql` | Per-user pin/archive ScyllaDB table |
| `server/migrations/pg/009_create_user_settings.sql` | User preferences PG table |
| `server/migrations/pg/010_create_contacts.sql` | Contacts + block PG table |
| `server/crates/api-gateway/src/routes/conversation_settings.rs` | Pin/mute/archive endpoints |
| `server/crates/api-gateway/src/routes/contacts.rs` | Contact CRUD + block endpoints |
| `web-client/src/stores/contactStore.ts` | Contacts Zustand store |
| `web-client/src/stores/settingsStore.ts` | Settings Zustand store |
| `web-client/src/stores/themeStore.ts` | Dark/light theme toggle |
| `web-client/src/components/ContactsPanel.tsx` | Contacts UI panel |
| `web-client/src/components/ChatHeader.tsx` | Chat top bar |
| `web-client/src/components/SidebarHeader.tsx` | Sidebar top bar |
| `web-client/src/components/UserProfileDrawer.tsx` | Slide-out profile panel |
| `web-client/src/components/ui/Avatar.tsx` | Reusable avatar component |
| `web-client/src/components/ui/ContextMenu.tsx` | Right-click menu |
| `web-client/src/types/api.ts` | API type definitions |
| `web-client/src/types/ws.ts` | WebSocket type definitions |
| `web-client/src/lib/colors.ts` | Deterministic avatar colors |
| `web-client/src/lib/time.ts` | Relative timestamp formatting |
| `web-client/tsconfig.json` | TypeScript strict config |
| `web-client/vite.config.ts` | Vite config (TypeScript) |

### Modified Files
| File | Changes |
|------|---------|
| `server/crates/api-gateway/src/routes/conversations.rs` | ConversationSummary enrichment, mark-read, delete with Kafka notification |
| `server/crates/api-gateway/src/routes/users.rs` | User settings GET/PUT endpoints |
| `server/crates/api-gateway/src/routes/mod.rs` | Register new route modules |
| `server/crates/api-gateway/src/main.rs` | Wire Redis + new routes |
| `server/crates/api-gateway/src/state.rs` | Add Redis ConnectionManager |
| `server/crates/common/src/redis_keys.rs` | Add `blocked_by()` function + test |
| `server/crates/message-router/src/router.rs` | SISMEMBER block check on SEND |
| All `web-client/src/**/*.jsx` → `.tsx` | TypeScript migration |
| All `web-client/src/**/*.js` → `.ts` | TypeScript migration |

---

## Stats
- **71 files changed**, +4,791 / -1,681 lines
- **108 server tests** passing
- PG migrations: 001–010 | ScyllaDB migrations: 001–003
