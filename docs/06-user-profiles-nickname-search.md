# 06 — User Profiles in Conversation List + Nickname Search

## Branch: `feat/user-profiles-nickname-search`
## PR: #4

## Overview
After implementing email/nickname+password login, the conversation sidebar still showed UUID shorthand for direct chats and required pasting full UUIDs to start conversations. This enhancement adds masked contact display, enriched conversation participants, and user search by nickname.

## What Changed

### Backend

#### Migration 008 — `server/migrations/pg/008_add_masked_contact.sql`
```sql
ALTER TABLE users ADD COLUMN phone_masked VARCHAR(20);
ALTER TABLE users ADD COLUMN email_masked VARCHAR(100);
```
Existing users have NULL. New registrations populate `phone_masked` on create, `email_masked` on registration completion.

#### Auth Service — `server/crates/auth-service/src/db.rs`
- **`mask_phone(phone)`** — `+1234567890` → `+1***7890` (keeps first digit + last 4)
- **`mask_email(email)`** — `test@example.com` → `t***@example.com` (keeps first char + domain)
- **`create_or_get_user`** — now computes and stores `phone_masked` on INSERT
- **`complete_registration`** — new `email_masked: Option<&str>` parameter, stored in UPDATE
- 2 new unit tests for mask functions (total: 23 auth tests)

#### Auth Service — `server/crates/auth-service/src/service.rs`
- `complete_registration()` computes `email_masked = email.map(db::mask_email)` and passes to db layer

#### API Gateway — `server/crates/api-gateway/src/routes/users.rs`
- **`UserProfile`** gains `phone_masked`, `email_masked` fields (returned by GET/PUT `/users/me`)
- **`PublicUserProfile`** — new struct: id, display_name, nickname, avatar_url, phone_masked, email_masked
- **`GET /users/{id}`** — lookup any user by UUID, returns `PublicUserProfile`
- **`GET /users/search?q=&limit=`** — nickname prefix search (`LIKE 'prefix%'`), min 2 chars, limit 1-20, returns `Vec<PublicUserProfile>`
- Route registration: `/users/search` before `/users/{id}` to avoid path conflict

#### API Gateway — `server/crates/api-gateway/src/routes/conversations.rs`
- **`ParticipantInfo`** — user_id, display_name, nickname, avatar_url, phone_masked, email_masked
- **`ConversationSummary`** gains `participants: Vec<ParticipantInfo>`
- **Enrichment flow in `list_conversations`**:
  1. Query ScyllaDB `user_conversations` for conversation IDs
  2. For each conversation, query `conversation_members` for member user_ids
  3. Collect all distinct member IDs (excluding caller)
  4. Batch-fetch profiles from PostgreSQL: `WHERE id = ANY($1)`
  5. Build `HashMap<Uuid, ParticipantInfo>`, attach to each ConversationSummary

### Frontend

#### `web-client/src/lib/api.js`
- `getUserById(userId)` — `GET /api/v1/users/{id}`
- `searchUsers(query, limit)` — `GET /api/v1/users/search?q=&limit=`

#### `web-client/src/components/ConversationItem.jsx`
- Direct chats: shows `participant.display_name || participant.nickname` as name
- Shows `participant.phone_masked || participant.email_masked` as subtitle
- Groups: unchanged (shows group name)

#### `web-client/src/components/NewChatDialog.jsx`
- Input: "Search by nickname or paste user ID"
- `looksLikeUuid()` helper — skips search for UUID-like input
- Debounced search (300ms) via `useEffect` + `useRef` timer
- Dropdown shows results: @nickname, display_name, masked contact
- Click result → selected user chip with clear button
- Create uses `selectedUser.id` or raw input as fallback

#### `web-client/src/components/UserInfo.jsx`
- Shows `@{nickname}` below display name
- Shows masked phone/email as identity confirmation

## New API Endpoints
```
GET /api/v1/users/{id}              → PublicUserProfile
GET /api/v1/users/search?q=&limit=  → Vec<PublicUserProfile>
```

## Test Results
- 107 passing server tests (23 auth + 39 common + 18 group + 4 search + 20 media + 3 push)
- Clippy clean, fmt clean
- Web client build: ~390KB JS + 16KB CSS
