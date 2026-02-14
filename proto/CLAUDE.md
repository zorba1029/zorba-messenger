# proto/ — Protobuf Schema Definitions

## Purpose
Central schema definitions shared by ALL server crates and mobile clients.
This is the single source of truth for the wire protocol.

## Tool
Use `buf` (buf.build) for linting, breaking change detection, and code generation.

## Commands
```bash
buf lint           # Lint all .proto files
buf generate       # Generate Rust + Kotlin + Swift code
buf breaking --against .git#branch=main  # Check breaking changes
```

## File Structure
```
proto/
├── buf.yaml              # buf configuration
├── buf.gen.yaml          # code generation config
├── messenger/v1/         # versioned package
│   ├── common.proto      # shared types (UUIDv7 wrappers, timestamps)
│   ├── envelope.proto    # top-level Envelope message
│   ├── message.proto     # MessageContent, MediaAttachment, LinkPreview
│   ├── group.proto       # GroupInfo, MemberRole, GroupEvent
│   ├── presence.proto    # PresenceUpdate, TypingIndicator
│   ├── reaction.proto    # ReactionPayload, ReactionAction
│   ├── media.proto       # UploadRequest/Response, MediaMetadata
│   ├── auth.proto        # AuthRequest/Response, TokenRefresh
│   └── sync.proto        # SyncRequest/Response, DeltaSync
```

## Key Design Rules
- Package: `messenger.v1`
- All IDs are `string` type (UUIDv7 serialized as hyphenated string)
- Timestamps are `int64` (unix milliseconds)
- Use `oneof` for polymorphic payloads
- Every message must have a comment explaining its purpose
- Field numbers 1-15 are reserved for frequently used fields (1-byte encoding)

## EventType Enum (IMPORTANT — used everywhere)
```protobuf
enum EventType {
  EVENT_TYPE_UNSPECIFIED = 0;
  SEND = 1;
  ACK = 2;
  DELIVERY_ACK = 3;
  READ_RECEIPT = 4;
  EDIT = 5;
  DELETE = 6;
  REACTION = 7;
  TYPING_START = 8;
  TYPING_STOP = 9;
  PRESENCE_UPDATE = 10;
  SYNC_REQUEST = 11;
  SYNC_RESPONSE = 12;
  GROUP_EVENT = 13;
  MEDIA_UPLOAD_COMPLETE = 14;
  CALL_SIGNAL = 15;
}
```

## Envelope — The Universal Wire Message
Every WebSocket frame and Kafka message is an Envelope:
```protobuf
message Envelope {
  string event_id = 1;
  EventType type = 2;
  string conversation_id = 3;
  string sender_id = 4;
  int64 timestamp = 5;
  MessageContent payload = 6;
  ServerMetadata server_meta = 7;
  oneof optional_payload {
    GroupEventPayload group_event = 14;
    ReactionPayload reaction = 15;
    CallSignalPayload call_signal = 16;
  }
}

message ServerMetadata {
  int64 sequence_num = 1;      // server-assigned, per conversation
  int64 server_timestamp = 2;  // server receipt time
  string server_id = 3;        // which server processed this
}
```

## Code Generation Targets
- **Rust**: `prost` + `tonic` (for gRPC if needed)
  - Output: `server/crates/common/src/proto/`
- **Kotlin**: `protobuf-kotlin` (standalone Android app)
  - Output: `mobile/android/app/src/main/proto/`
- **Swift**: `swift-protobuf`
  - Output: `mobile/ios/Messenger/Proto/`

## Versioning
- Current: `v1`
- Breaking changes → new package version `v2`
- Use `buf breaking` in CI to prevent accidental breaks
