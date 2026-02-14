# Phase 4 — Media Upload + Push Notifications + Call Signaling

## Status: COMPLETE

## What Was Built

### Media Service (`server/crates/media-service/`)
- Presigned URL upload flow: initiate (get presigned PUT URL) → client uploads directly to MinIO/S3 → complete (verify + finalize)
- `StorageService` wrapping aws-sdk-s3 client configured for MinIO (force path style, custom endpoint)
  - Presigned PUT URLs (1-hour expiry) with content-type and content-length conditions
  - Presigned GET URLs (24-hour expiry) for downloads
  - HEAD object checks for upload verification
- PostgreSQL CRUD for `media_uploads` table (create, get, complete, fail, list)
- File validation by type and size:
  - Images (JPEG, PNG, GIF, WebP): 20MB max
  - Video (MP4, QuickTime, WebM): 100MB max
  - Audio (AAC, MPEG, OGG, Opus): 20MB max
  - Documents: 100MB max
- Storage key pattern: `{user_id}/{year}/{month}/{upload_id}_{original|thumb}.{ext}`
- `MediaError` enum with `From<MediaError> for AppError`
- 20 unit tests

### Push Service (`server/crates/push-service/`)
- Device registration, listing, and unregistration via PostgreSQL
- Dev-mode push logging (`tracing::info` instead of actual FCM/APNs calls)
- `PushNotification` + `PushData` models for structured notification payloads
- Production FCM/APNs integration is TODO (placeholder ready)
- 3 unit tests

### Call Signaling (`proto/messenger/v1/envelope.proto` + `message-router`)
- `CallSignalPayload` proto message (call_id, signal_type, sdp, target_user_id)
- `CallSignalType` enum: OFFER, ANSWER, ICE_CANDIDATE, HANGUP, REJECT, BUSY
- `call_signal = 16` added to Envelope oneof
- Message router relays CALL_SIGNAL directly to target user — ephemeral, no persistence
- Offline targets receive push notification with type="call"

### API Gateway Updates (`server/crates/api-gateway/`)
- 3 media routes:
  - `POST /media/upload` — initiate upload (returns presigned URL + upload_id)
  - `POST /media/upload/:id/complete` — confirm upload (returns metadata + download URL)
  - `GET /media/:id` — get media metadata + presigned download URL
- 3 device routes:
  - `POST /users/me/devices` — register device
  - `GET /users/me/devices` — list user's devices
  - `DELETE /users/me/devices/:id` — unregister device
- `MediaService`, `PushService`, and `StorageService` added to AppState
- MinIO/S3 config wired from `default.toml` storage settings

### PostgreSQL Migration
- `006_create_media.sql`: `media_uploads` table with status tracking (pending → completed → failed), indexes on user_id and pending status

## Test Results
93 tests passing (39 common + 9 auth + 18 group + 4 search + 20 media + 3 push), clippy clean, fmt clean

## Architecture Note
Media uploads use a presigned URL pattern — the API gateway never handles file bytes. Clients upload directly to MinIO/S3 using the presigned PUT URL, then call the complete endpoint to finalize. This keeps the gateway stateless and avoids large request body handling. Call signaling is purely ephemeral relay — no call state is persisted, making it a lightweight addition to the existing message routing pipeline.
