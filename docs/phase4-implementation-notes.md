# Phase 4 — Media Upload + Push Notifications + Call Signaling

## Branch: `feat/phase4-media-push-calls`

## Overview
Phase 4 adds media file uploads via presigned URLs (MinIO/S3), push notification infrastructure (dev-mode logging), and basic WebRTC call signaling relay. It builds on the existing proto stubs (`media.proto`, `message.proto` Attachment types) and infrastructure (MinIO running on port 9000).

## What Already Exists
- **Proto**: `UploadRequest`, `UploadResponse` in `media.proto`; `Attachment`, `AttachmentType` (IMAGE/VIDEO/AUDIO/DOCUMENT/VOICE_NOTE) in `message.proto`; `CALL_SIGNAL = 15` and `MEDIA_UPLOAD_COMPLETE = 14` in EventType
- **Config**: `storage.endpoint`, `storage.bucket`, `storage.access_key`, `storage.secret_key`, `storage.region` in `default.toml`
- **Docker**: MinIO on port 9000 (S3 API), 9001 (console); bucket `messenger-media`
- **PG migration 002**: `devices` table with `push_token TEXT`, `platform VARCHAR(20)`
- **Message router**: Routes to online (Kafka) or offline (ScyllaDB queue) — offline path is where push should trigger
- **media-service**: Empty stub crate
- **push-service**: Empty stub crate

---

## Part A — Media Service Library

### A1. PostgreSQL migration `006_create_media.sql`
**File**: `server/migrations/pg/006_create_media.sql`

```sql
CREATE TABLE IF NOT EXISTS media_uploads (
    id              UUID PRIMARY KEY,
    user_id         UUID NOT NULL REFERENCES users(id),
    conversation_id UUID,
    filename        VARCHAR(255) NOT NULL,
    mime_type       VARCHAR(100) NOT NULL,
    size_bytes      BIGINT NOT NULL,
    storage_key     TEXT NOT NULL,
    thumbnail_key   TEXT,
    status          VARCHAR(20) NOT NULL DEFAULT 'pending',
    width           INT,
    height          INT,
    duration_seconds INT,
    metadata        JSONB NOT NULL DEFAULT '{}',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at    TIMESTAMPTZ
);

CREATE INDEX idx_media_uploads_user ON media_uploads(user_id);
CREATE INDEX idx_media_uploads_status ON media_uploads(status) WHERE status = 'pending';
```

Status values: `pending` (presigned URL generated), `completed` (upload confirmed), `failed`

### A2. Workspace dependency
**File**: `server/Cargo.toml`

Add to `[workspace.dependencies]`:
```toml
aws-sdk-s3 = "1"
aws-config = "1"
image = "0.25"
```

### A3. Media service Cargo.toml
**File**: `server/crates/media-service/Cargo.toml`

```toml
[dependencies]
messenger-common = { path = "../common" }
tokio = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
uuid = { workspace = true }
tracing = { workspace = true }
thiserror = { workspace = true }
anyhow = { workspace = true }
sqlx = { workspace = true }
aws-sdk-s3 = { workspace = true }
aws-config = { workspace = true }
chrono = { workspace = true }
```

### A4. Media service models
**File**: `server/crates/media-service/src/models.rs`

Structs:
- `MediaUpload` — mirrors PG table: id, user_id, conversation_id, filename, mime_type, size_bytes, storage_key, thumbnail_key, status, width, height, duration_seconds, metadata, created_at, completed_at
- `InitiateUploadRequest` — filename, mime_type, size_bytes, conversation_id (optional)
- `InitiateUploadResponse` — upload_id, upload_url, expires_at
- `CompleteUploadResponse` — upload_id, media_url, thumbnail_url, metadata
- `MediaMetadata` — url, thumbnail_url, mime_type, size_bytes, width, height, duration_seconds

Validation constants:
```rust
const MAX_IMAGE_SIZE: i64 = 20 * 1024 * 1024;      // 20MB
const MAX_VIDEO_SIZE: i64 = 100 * 1024 * 1024;     // 100MB
const MAX_AUDIO_SIZE: i64 = 20 * 1024 * 1024;      // 20MB
const MAX_DOCUMENT_SIZE: i64 = 100 * 1024 * 1024;  // 100MB

const ALLOWED_IMAGE_TYPES: &[&str] = &["image/jpeg", "image/png", "image/gif", "image/webp"];
const ALLOWED_VIDEO_TYPES: &[&str] = &["video/mp4", "video/quicktime", "video/webm"];
const ALLOWED_AUDIO_TYPES: &[&str] = &["audio/aac", "audio/mpeg", "audio/ogg", "audio/opus"];
```

### A5. Media service error types
**File**: `server/crates/media-service/src/error.rs`

```rust
#[derive(Error, Debug)]
pub enum MediaError {
    #[error("not found")]
    NotFound,
    #[error("validation: {0}")]
    Validation(String),
    #[error("file too large: max {max_bytes} bytes")]
    FileTooLarge { max_bytes: i64 },
    #[error("unsupported mime type: {0}")]
    UnsupportedType(String),
    #[error("upload not in pending state")]
    InvalidState,
    #[error("storage: {0}")]
    Storage(String),
    #[error("database: {0}")]
    Database(String),
}
```

Impl `From<MediaError> for AppError`.

### A6. Media service DB operations
**File**: `server/crates/media-service/src/db.rs`

- `create_upload(pool, upload) -> Result<MediaUpload>`
- `get_upload(pool, upload_id) -> Result<Option<MediaUpload>>`
- `complete_upload(pool, upload_id, thumbnail_key, width, height, duration) -> Result<MediaUpload>`
- `fail_upload(pool, upload_id) -> Result<()>`
- `list_user_uploads(pool, user_id, limit) -> Result<Vec<MediaUpload>>`

### A7. Media service S3 operations
**File**: `server/crates/media-service/src/storage.rs`

```rust
pub struct StorageService {
    client: aws_sdk_s3::Client,
    bucket: String,
}
```

Methods:
- `new(endpoint, bucket, access_key, secret_key, region) -> Result<Self>` — create S3 client configured for MinIO (force path style, custom endpoint)
- `generate_presigned_upload_url(key, content_type, max_bytes) -> Result<(String, DateTime)>` — presigned PUT with content-type and content-length conditions, expires in 1 hour
- `generate_presigned_download_url(key) -> Result<String>` — presigned GET, expires in 24 hours
- `object_exists(key) -> Result<bool>` — HEAD object check
- `get_object_size(key) -> Result<i64>` — HEAD to verify actual size after upload
- `delete_object(key) -> Result<()>` — for cleanup

Storage key pattern: `{user_id}/{year}/{month}/{upload_id}_{original|thumb}.{ext}`

### A8. Media service main service
**File**: `server/crates/media-service/src/service.rs`

```rust
pub struct MediaService {
    pg_pool: PgPool,
    storage: StorageService,
}
```

Methods:
- `initiate_upload(user_id, req) -> Result<InitiateUploadResponse>`:
  1. Validate mime_type is allowed
  2. Validate size_bytes within limits for this type
  3. Generate storage_key from user_id + UUIDv7 upload_id + extension
  4. Create `media_uploads` row in PG (status=pending)
  5. Generate presigned PUT URL from S3/MinIO
  6. Return upload_id + presigned URL + expiry

- `complete_upload(user_id, upload_id) -> Result<CompleteUploadResponse>`:
  1. Get upload record from PG, verify status=pending, verify user_id matches
  2. Verify object exists in S3 (HEAD request)
  3. Verify actual size matches (or is within limits)
  4. Generate presigned download URL
  5. Update PG record to status=completed
  6. Return media metadata (url, thumbnail_url, mime_type, etc.)

- `get_download_url(upload_id) -> Result<String>`:
  1. Get upload record, verify completed
  2. Generate presigned download URL

### A9. Module exports
**File**: `server/crates/media-service/src/lib.rs`

```rust
pub mod db;
pub mod error;
pub mod models;
pub mod service;
pub mod storage;

pub use error::MediaError;
pub use models::*;
pub use service::MediaService;
```

---

## Part B — Push Notification Service (Dev Mode)

### B1. Push service Cargo.toml
**File**: `server/crates/push-service/Cargo.toml`

```toml
[dependencies]
messenger-common = { path = "../common" }
tokio = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
uuid = { workspace = true }
tracing = { workspace = true }
thiserror = { workspace = true }
anyhow = { workspace = true }
sqlx = { workspace = true }
```

No FCM/APNs SDK needed yet — dev mode just logs.

### B2. Push service models
**File**: `server/crates/push-service/src/models.rs`

```rust
pub struct PushNotification {
    pub recipient_id: UserId,
    pub title: String,
    pub body: String,
    pub data: PushData,
}

pub struct PushData {
    pub conversation_id: String,
    pub message_id: String,
    pub sender_id: String,
    pub notification_type: String,  // "message", "group_invite", "call"
}

pub struct DeviceInfo {
    pub device_id: uuid::Uuid,
    pub user_id: UserId,
    pub platform: String,
    pub push_token: Option<String>,
}
```

### B3. Push service DB operations
**File**: `server/crates/push-service/src/db.rs`

- `get_user_devices(pool, user_id) -> Result<Vec<DeviceInfo>>` — SELECT from devices WHERE user_id = ?
- `register_device(pool, user_id, device_name, platform, push_token) -> Result<DeviceInfo>`
- `update_push_token(pool, device_id, push_token) -> Result<()>`
- `remove_device(pool, device_id) -> Result<()>`

### B4. Push service main service
**File**: `server/crates/push-service/src/service.rs`

```rust
pub struct PushService {
    pg_pool: PgPool,
    dev_mode: bool,  // when true, just log instead of sending
}
```

Methods:
- `new(pg_pool, dev_mode) -> Self`
- `send_notification(notification) -> Result<()>`:
  1. Get user's devices from PG
  2. For each device with a push_token:
     - If dev_mode: `info!("DEV PUSH to {} ({}): {} - {}", device.platform, device.push_token, title, body)`
     - If not dev_mode: would call FCM/APNs (placeholder for production)
  3. Return Ok regardless (push is best-effort)

- `register_device(user_id, device_name, platform, push_token) -> Result<DeviceInfo>`
- `unregister_device(device_id) -> Result<()>`

### B5. Module exports
**File**: `server/crates/push-service/src/lib.rs`

```rust
pub mod db;
pub mod models;
pub mod service;

pub use models::*;
pub use service::PushService;
```

---

## Part C — Proto: CallSignalPayload

### C1. New proto message
**File**: `proto/messenger/v1/envelope.proto`

```protobuf
// CallSignalPayload for WebRTC call signaling
message CallSignalPayload {
  // Call ID (UUIDv7) — shared between caller and callee
  string call_id = 1;
  // Signal type
  CallSignalType signal_type = 2;
  // SDP offer/answer or ICE candidate (JSON string)
  string sdp = 3;
  // Target user ID (for initial offer)
  string target_user_id = 4;
}

enum CallSignalType {
  CALL_SIGNAL_TYPE_UNSPECIFIED = 0;
  CALL_OFFER = 1;
  CALL_ANSWER = 2;
  ICE_CANDIDATE = 3;
  CALL_HANGUP = 4;
  CALL_REJECT = 5;
  CALL_BUSY = 6;
}
```

### C2. Add to Envelope oneof
```protobuf
oneof payload {
  ...
  CallSignalPayload call_signal = 16;
}
```

### C3. Regenerate proto
Run `cd proto && buf generate`

---

## Part D — Message Router: Push + Call Relay

### D1. Push notification on offline routing
**File**: `server/crates/message-router/src/routing.rs`

When a message is routed to an offline user, also publish a push notification event.

Option 1 (simple, Phase 4): Add PushService as a dependency to message-router, call `push_service.send_notification()` directly from `route_to_offline_user()`.

Option 2 (scalable): Publish to a Kafka topic `notifications.pending` and have a separate push-service consumer. This decouples push from routing.

**Decision**: Option 1 for Phase 4 (simpler). Option 2 for Phase 5 (K8s scale).

Changes to `routing.rs`:
```rust
pub struct RoutingService {
    kafka_producer: Arc<FutureProducer>,
    persistence: Arc<PersistenceService>,
    push_service: Arc<PushService>,  // NEW
    outbound_topic_prefix: String,
}
```

In `route_to_offline_user()`:
```rust
// After enqueuing to offline_queue...
if let Err(e) = self.push_service.send_notification(PushNotification {
    recipient_id: *recipient_id,
    title: "New message".to_string(),
    body: "You have a new message".to_string(),
    data: PushData { ... },
}).await {
    warn!("Push notification failed (non-fatal): {}", e);
}
```

### D2. Call signal relay
**File**: `server/crates/message-router/src/router.rs`

Add match arm:
```rust
EventType::CallSignal => self.handle_call_signal(envelope, payload).await,
```

`handle_call_signal()`:
1. Parse sender_id from envelope
2. Extract CallSignalPayload from oneof
3. Parse target_user_id from payload
4. Route the envelope directly to target_user_id (no persistence needed — calls are ephemeral)
5. If target is offline, send push notification with type="call"

---

## Part E — API Gateway: Media + Device Routes

### E1. Update Cargo.toml
Add:
```toml
messenger-media-service = { path = "../media-service" }
messenger-push-service = { path = "../push-service" }
```

### E2. Update AppState
Add MediaService and PushService:
```rust
pub struct AppState {
    // ... existing ...
    pub media_service: Arc<MediaService>,
    pub push_service: Arc<PushService>,
}
```

### E3. Update main.rs
Initialize MediaService (needs StorageService with MinIO config) and PushService:
```rust
let storage_service = StorageService::new(
    &config.storage.endpoint,
    &config.storage.bucket,
    &config.storage.access_key,
    &config.storage.secret_key,
    &config.storage.region,
)?;
let media_service = Arc::new(MediaService::new(pg_pool.clone(), storage_service));
let push_service = Arc::new(PushService::new(pg_pool.clone(), true)); // dev_mode=true
```

### E4. Media routes
**File**: `server/crates/api-gateway/src/routes/media.rs` (NEW)

```
POST   /media/upload              → initiate_upload (returns presigned URL)
POST   /media/upload/:id/complete → complete_upload (confirms upload, returns metadata)
GET    /media/:id                 → get_media (returns metadata + presigned download URL)
```

#### POST /media/upload
Request body: `{ filename, mime_type, size_bytes, conversation_id? }`
- Delegate to `media_service.initiate_upload(user_id, req)`
- Return 201 with `{ upload_id, upload_url, expires_at }`

#### POST /media/upload/:id/complete
- Delegate to `media_service.complete_upload(user_id, upload_id)`
- Return 200 with `{ upload_id, media_url, thumbnail_url, metadata }`

#### GET /media/:id
- Delegate to `media_service.get_download_url(upload_id)`
- Return 200 with `{ url, expires_at }`

### E5. Device routes
**File**: `server/crates/api-gateway/src/routes/devices.rs` (NEW)

```
POST   /users/me/devices          → register_device
DELETE /users/me/devices/:id      → unregister_device
```

#### POST /users/me/devices
Request body: `{ device_name, platform, push_token }`
- Delegate to `push_service.register_device(user_id, ...)`
- Return 201 with device info

#### DELETE /users/me/devices/:id
- Delegate to `push_service.unregister_device(device_id)`
- Return 204

### E6. Update routes/mod.rs
Add `pub mod media;` and `pub mod devices;`.

### E7. Wire routes in main.rs
```rust
let protected_routes = Router::new()
    // ... existing ...
    .merge(routes::media::media_routes())
    .merge(routes::devices::device_routes())
```

---

## Part F — Message Router: Media in Messages

### F1. Update handle_send
When a SEND message has attachments in its MessageContent, the media_url should be stored in the `messages_by_conversation` table. Currently `persist_message()` doesn't extract media_url from the envelope.

**File**: `server/crates/message-router/src/persistence.rs`

Update `persist_message()` to also extract and store `media_url` if the MessageContent has attachments:
```rust
// In persist_message():
let media_url = if let Some(envelope::Payload::Message(ref content)) = envelope.payload {
    content.attachments.first().map(|a| a.url.clone())
} else {
    None
};

// Updated INSERT to include media_url
```

---

## Team Structure

### Agent 1: `media-impl` — Media Service + Storage + PG Migration
**Owns**: `media-service/src/*`, `migrations/pg/006_create_media.sql`, `server/Cargo.toml` (workspace deps)

### Agent 2: `push-impl` — Push Service + Device Management
**Owns**: `push-service/src/*`

### Agent 3: `api-wire` — API Gateway Routes + AppState + Proto + Router Integration
**Owns**: `api-gateway/src/*` (new routes + state + main.rs updates), `proto/envelope.proto` (CallSignalPayload), `message-router/src/routing.rs` (push integration), `message-router/src/router.rs` (call_signal handler)

## Execution Order
1. Team lead: Proto update (CallSignalPayload) + `buf generate` + workspace deps
2. Agent 1 (media-impl) + Agent 2 (push-impl) in parallel
3. Agent 3 (api-wire) after Agent 1 + 2 are done (needs MediaService + PushService types)
4. Final: build verification, clippy, fmt, test

## Verification
1. `cargo build --workspace` — compiles
2. `cargo test --workspace` — all existing + new tests pass
3. `cargo clippy --workspace -- -D warnings` — clean
4. `cargo fmt --all -- --check` — clean
5. Manual test: start docker infra → run PG migration 006 → start api-gateway → initiate upload → upload file to presigned URL → complete upload → verify media_url
