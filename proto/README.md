# Protobuf Schemas - Completed

## Generated Files

### Proto Definitions (proto/messenger/v1/)
- **common.proto** - Shared enums (MessageStatus, EventType, PresenceStatus)
- **envelope.proto** - Universal Envelope wire format with all payload types
- **message.proto** - MessageContent, Attachment types
- **presence.proto** - PresenceUpdate, TypingIndicator
- **auth.proto** - Registration and authentication flows
- **sync.proto** - Offline sync and delta sync messages
- **group.proto** - Stub for Phase 2 (group chat)
- **media.proto** - Stub for Phase 4 (media transfer)

### Configuration
- **buf.yaml** - Buf linting config (STANDARD rules, ENUM_VALUE_PREFIX disabled)
- **buf.gen.yaml** - Code generation config for Rust (prost plugin)

### Generated Code
- **server/crates/common/src/gen/messenger/v1/messenger.v1.rs** - 737 lines of Rust types
- All types include serde Serialize/Deserialize derives
- Successfully compiles with messenger-common crate

## Key Features
- All IDs are string (UUIDv7 serialized)
- Timestamps are int64 unix milliseconds
- Envelope oneof payload supports all Phase 1 event types
- Server metadata includes sequence numbers and timestamps

## Commands
```bash
cd proto
buf lint                # Validate schemas
buf generate            # Generate Rust code
```

## Next Steps
Task #3 (Common crate implementation) is now unblocked and can implement:
- UUIDv7 newtype wrappers (MessageId, UserId, etc.)
- Config loading
- Error types
- Crypto utilities
