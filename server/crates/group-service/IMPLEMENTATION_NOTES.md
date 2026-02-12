# Group Service — Implementation Notes

## What Was Built
- **models.rs**: Data models and request/response types:
  - `Group` — PostgreSQL model with id, conversation_id, name, description, avatar_url, owner_id, settings (JSONB), member_count, timestamps
  - `GroupMember` — group_id, user_id, role, joined_at, invited_by
  - `GroupInvite` — id, group_id, code (8-char alphanumeric), created_by, max_uses, use_count, expires_at
  - `MemberRole` enum (Owner, Admin, Member) with permission methods: can_edit_info, can_add_members, can_remove_members, can_manage_roles, can_delete_group, can_create_invite, outranks()
  - `to_scylla_role()` for conversion to ScyllaDB tinyint (0=member, 1=admin, 2=owner)
  - Request types: CreateGroupRequest, UpdateGroupRequest, AddMembersRequest, ChangeRoleRequest
  - Response types: GroupResponse, GroupMemberResponse, InviteResponse (with From<> impls)
- **error.rs**: GroupError enum with 8 variants (NotFound, Forbidden, Validation, AlreadyMember, NotMember, RateLimited, Database, Scylla) and From<GroupError> for AppError mapping
- **db.rs**: 16 PostgreSQL operations:
  - `create_group`, `get_group`, `get_group_by_conversation`, `update_group` (COALESCE pattern), `delete_group`
  - `add_member`, `remove_member`, `get_member`, `list_members`, `update_member_role`
  - `increment_member_count` (atomic delta)
  - `add_member_with_count_increment` (transactional — member insert + count update in single PG transaction)
  - `create_invite`, `get_invite_by_code`, `increment_invite_use`
  - `users_exist` (batch existence check with ANY($1))
  - `list_groups_for_user` (JOIN query)
- **scylla.rs**: 4 ScyllaDB operations:
  - `create_conversation` — inserts into conversations table (type=1 for group)
  - `add_conversation_member` — inserts into conversation_members + user_conversations (dual write)
  - `remove_conversation_member` — deletes from conversation_members, then looks up and deletes from user_conversations (documented race condition)
  - `update_member_role` — updates role in conversation_members
- **service.rs**: GroupService orchestrating PG + ScyllaDB + Redis:
  - `create_group` — rate limit check, validate name, create in PG, create conversation in ScyllaDB, add owner as member in both, add initial members
  - `get_group`, `update_group` (admin+), `delete_group` (owner only)
  - `add_members` (admin+, validates user existence), `remove_member` (admin+, outranks check), `leave_group` (owner cannot leave)
  - `change_role` (owner only, cannot set to Owner), `list_members`, `list_user_groups`
  - `create_invite` (admin+, 7-day expiry), `join_via_invite` (validates expiry + max uses)
  - Private helpers: `get_actor_role`, `add_single_member`, `check_create_rate_limit`
  - `generate_invite_code()` — 8-char alphanumeric random code (62^8 possibilities)
- Library crate — used as dependency by api-gateway

## Design Decisions
- **Dual-write pattern**: Group metadata in PostgreSQL (strong consistency, JOINs), conversation membership in ScyllaDB (fast message routing). PG is authoritative for membership.
- **Transactional member add**: `add_member_with_count_increment` wraps member insert + count update in a PG transaction to prevent count drift
- **Hierarchical permissions**: Owner > Admin > Member. `outranks()` method prevents admins from removing other admins or the owner.
- **Rate limiting**: Max 10 group creations per user per day via Redis INCR with 24h TTL (key from `common::redis_keys::group_create_rate`)
- **ScyllaDB remove race condition**: Documented in code comments. When removing from `user_conversations`, `last_message_at` is queried first then used in DELETE. If a new message arrives between query and delete, the row may not be cleaned up. Accepted because: small race window, infrequent operation, orphaned row has no functional impact.

## Resolved Issues (Phases 1-4)
- [x] Full group lifecycle implemented (Phase 2) — create, get, update, delete
- [x] Member management implemented (Phase 2) — add, remove, leave, role change with permission checks
- [x] Invite system implemented (Phase 2) — create invite codes, join via invite, expiry + max uses validation
- [x] Dual-write to PG + ScyllaDB implemented (Phase 2) — conversations and conversation_members synced
- [x] User existence validation for add_members — prevents adding non-existent users

## Remaining TODOs
- [ ] P1: Race condition between PG and ScyllaDB dual-writes — if PG write succeeds but ScyllaDB fails, data is inconsistent (documented in code, low probability)
- [ ] P2: Group settings enforcement (who_can_send, who_can_add_members, etc.) — settings JSONB exists but not enforced in permission checks
- [ ] P2: Ownership transfer (currently cannot change owner role)
- [ ] P2: GROUP_EVENT Kafka publishing when membership changes (for real-time notification to group members)
- [ ] P2: Integration tests with real PostgreSQL/ScyllaDB/Redis

## Test Coverage
- 18 tests across 3 modules:
  - models.rs: 8 tests (role parsing, roundtrip, owner/admin/member permissions, outranks ordering, to_scylla_role)
  - error.rs: 8 tests (all GroupError variants map correctly to AppError with proper status codes and error types)
  - service.rs: 3 tests (invite code length, alphanumeric, uniqueness)
