# Phase 2 — Group Chat + Member Management

## Status: COMPLETE

## What Was Built

### Group Service (`server/crates/group-service/`)
- Full group lifecycle: create, get, update, delete
- Member management: add, remove, list, role change
- Role-based permissions: Owner > Admin > Member
- Invite system with codes (create, join via invite)
- Dual-write to PostgreSQL (groups, group_members, group_invites) and ScyllaDB (conversations, conversation_members, user_conversations)
- Rate limiting for group creation via Redis
- Atomic member count updates via SQL transactions
- User existence validation before adding members
- 18 unit tests

### API Gateway Updates
- 10 group endpoints wired into protected routes
- ScyllaDB session added to AppState
- Real conversation routes replacing stubs (list, create 1:1, message history)

### PostgreSQL Migration
- `005_create_groups.sql`: groups, group_members, group_invites tables

### Proto Updates
- `GroupEventPayload` + `GroupEventType` enum in group.proto
- `group_event = 14` added to Envelope oneof

## Key Commits
- `d3b318b` — feat: implement Phase 2 — group chat + member management

## Test Results
70 tests passing (39 common + 9 auth + 18 group + 4 search), clippy clean, fmt clean

## Architecture Note
Message routing already supported N recipients via `conversation_members` table from Phase 1.
Phase 2 just needed the ability to create group conversations and manage members — the message pipeline worked unchanged.
