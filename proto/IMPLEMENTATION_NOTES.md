# Proto — Implementation Notes

## What Was Built
- 8 `.proto` files in `messenger/v1/`: common, envelope, message, auth, presence, sync, group, media
- `buf.yaml` + `buf.gen.yaml` for prost code generation
- Generated Rust code (919 lines) in `server/crates/common/src/gen/messenger/v1/`
- All types have serde Serialize/Deserialize derives
- Envelope uses `oneof payload` pattern for polymorphic payloads per EventType

## Design Decisions
- **Envelope uses `oneof payload`** instead of single `MessageContent payload` field — allows polymorphic payloads per EventType (better than root CLAUDE.md spec)
- **TYPING split into TYPING_START/TYPING_STOP** — enables proper show/hide UX for typing indicators
- **15 EventTypes defined**: SEND, ACK, DELIVERY_ACK, READ_RECEIPT, EDIT, DELETE, REACTION, TYPING_START, TYPING_STOP, PRESENCE_UPDATE, SYNC_REQUEST, SYNC_RESPONSE, GROUP_EVENT, MEDIA_UPLOAD_COMPLETE, CALL_SIGNAL

## Resolved Issues (Phases 1-4)
- [x] ReactionPayload added (Phase 3) — includes message_id, emoji, and ReactionAction enum (ADD/REMOVE)
- [x] GroupEventPayload added (Phase 2) — includes group_id, event_type, actor_id, target_user_id, new_role, group_info
- [x] GroupEventType enum added (Phase 2) — GROUP_CREATED, GROUP_UPDATED, GROUP_DELETED, MEMBER_ADDED, MEMBER_REMOVED, MEMBER_LEFT, ROLE_CHANGED
- [x] CallSignalPayload added (Phase 4) — includes call_id, signal_type, sdp, target_user_id
- [x] CallSignalType enum added (Phase 4) — CALL_OFFER, CALL_ANSWER, ICE_CANDIDATE, CALL_HANGUP, CALL_REJECT, CALL_BUSY
- [x] EditPayload added (Phase 3) — message_id, new_content (MessageContent), edited_at
- [x] DeletePayload added (Phase 3) — message_id, delete_for_everyone flag, deleted_at
- [x] Envelope oneof payload covers all 11 payload types: message, ack, delivery_ack, read_receipt, edit, delete, typing, presence, group_event, reaction, call_signal
- [x] GroupInfo message with group_id, name, avatar_url, description, creator_id, created_at
- [x] MemberRole enum: MEMBER, ADMIN, OWNER
- [x] MessageContent with reply_to metadata, attachments (IMAGE, VIDEO, AUDIO, DOCUMENT, VOICE_NOTE), status enum
- [x] Output path in buf.gen.yaml now points to `src/gen/` (matches actual codebase)

## Remaining TODOs
- [ ] P2: MEDIA_UPLOAD_COMPLETE EventType defined but no dedicated payload message (media uses the existing UploadRequest/UploadResponse in media.proto)
- [ ] P2: AckPayload lacks structured error fields (success, error_code, error_message) for rejected messages
- [ ] P2: No Kotlin/Swift code generation in buf.gen.yaml (add when mobile development starts)
- [ ] P2: Add Kotlin + Swift plugins to buf.gen.yaml for KMP shared module and SwiftUI app

## Test Coverage
- No unit tests in proto/ (validation is done via `buf lint`)
- Generated code is tested indirectly through all server crates that serialize/deserialize protobuf messages
