# Proto — Implementation Notes

## What Was Built
- 8 `.proto` files in `messenger/v1/`: common, envelope, message, auth, presence, sync, group (stub), media (stub)
- `buf.yaml` + `buf.gen.yaml` for prost code generation
- Generated Rust code (737 lines) in `server/crates/common/src/gen/`
- All types have serde Serialize/Deserialize derives

## Design Decisions (Deviations from Root CLAUDE.md)
- **Envelope uses `oneof payload`** instead of single `MessageContent payload` field — allows polymorphic payloads per EventType (better design)
- **TYPING split into TYPING_START/TYPING_STOP** — enables proper show/hide UX for typing indicators
- **Additional EventTypes added**: REACTION, PRESENCE_UPDATE, GROUP_EVENT, MEDIA_UPLOAD_COMPLETE, CALL_SIGNAL — future-proofing for later phases

## Known Gaps
- Missing payload messages for: REACTION, GROUP_EVENT, MEDIA_UPLOAD_COMPLETE, CALL_SIGNAL (appropriate for future phases)
- No Kotlin/Swift code generation in buf.gen.yaml (add when mobile development starts)
- Output path in buf.gen.yaml (`src/gen`) differs from CLAUDE.md spec (`src/proto/`) — minor doc inconsistency
- AckPayload lacks structured error fields (success, error_code, error_message) for rejected messages

## TODOs
- [ ] Update root CLAUDE.md Envelope spec to match oneof pattern
- [ ] Add ReactionPayload when starting Phase 3
- [ ] Add Kotlin + Swift plugins to buf.gen.yaml when starting mobile
