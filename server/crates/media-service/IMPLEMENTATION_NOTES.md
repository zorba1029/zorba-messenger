# Media Service — Implementation Notes

## What Was Built
- **models.rs**: Data models, request/response types, and file validation:
  - `MediaUpload` — PostgreSQL model with id, user_id, conversation_id, filename, mime_type, size_bytes, storage_key, thumbnail_key, status, width, height, duration_seconds, metadata (JSONB), timestamps
  - `InitiateUploadRequest` / `InitiateUploadResponse` — upload_id, presigned upload_url, expires_at
  - `CompleteUploadResponse` — upload_id, media_url, thumbnail_url, mime_type, size_bytes
  - `MediaMetadataResponse` — upload_id, url, filename, mime_type, size_bytes
  - `validate_upload()` — validates MIME type is allowed and size is within limits
  - Size limits: images 20MB, videos 100MB, audio 20MB, documents 100MB
  - Allowed MIME types: image/jpeg, image/png, image/gif, image/webp, video/mp4, video/quicktime, video/webm, audio/aac, audio/mpeg, audio/ogg, audio/opus, application/pdf, application/zip, application/msword, application/vnd.openxmlformats-officedocument.wordprocessingml.document
- **error.rs**: MediaError enum with 7 variants (NotFound, Validation, FileTooLarge, UnsupportedType, InvalidState, Storage, Database) and From<MediaError> for AppError mapping
- **db.rs**: 4 PostgreSQL CRUD operations:
  - `create_upload` — insert with all fields, RETURNING
  - `get_upload` — fetch by ID
  - `complete_upload` — conditional update (status='pending' -> 'completed', set completed_at), returns InvalidState if not pending
  - `list_user_uploads` — list recent uploads for a user, ordered by created_at DESC
- **storage.rs**: StorageService wrapping aws-sdk-s3 (works with MinIO in dev, S3 in prod):
  - `new()` — creates S3 client with endpoint, credentials, region, force_path_style (for MinIO)
  - `generate_presigned_upload_url()` — presigned PUT URL with 1-hour expiry
  - `generate_presigned_download_url()` — presigned GET URL with 24-hour expiry
  - `object_exists()` — HEAD object check (handles NotFound gracefully)
  - `generate_storage_key()` — deterministic key format: `{user_id}/{upload_id}.{ext}` (extracts extension from filename, falls back to "bin")
- **service.rs**: MediaService orchestrating DB + Storage:
  - `initiate_upload()` — validate file, create DB record (status=pending), generate presigned PUT URL
  - `complete_upload()` — verify ownership, check file exists in S3, mark completed in DB, return presigned download URL
  - `get_download_url()` — validate upload is completed, return presigned GET URL + metadata
- Library crate — used as dependency by api-gateway

## Design Decisions
- **Presigned URL pattern**: Server never handles raw file bytes. Client uploads directly to S3/MinIO via presigned PUT URL. This avoids memory pressure and scales independently.
- **Two-phase upload**: initiate (create record + presigned URL) -> client uploads -> complete (verify in storage + update DB). This ensures DB record exists before file, and completion is verified.
- **Ownership validation**: complete_upload checks user_id matches (returns NotFound to prevent information leakage)
- **Status machine**: pending -> completed (only valid transition, enforced by SQL WHERE status='pending')
- **Storage key format**: `{user_id}/{upload_id}.{ext}` — deterministic, avoids collisions, allows per-user prefixes for S3 lifecycle policies
- **Force path style**: Required for MinIO compatibility (not virtual-hosted buckets)

## Resolved Issues (Phases 1-4)
- [x] Full presigned URL upload flow implemented (Phase 4)
- [x] PostgreSQL CRUD for media_uploads table
- [x] File validation (MIME type allowlist + per-type size limits)
- [x] S3-compatible storage layer (works with MinIO dev, S3 prod)
- [x] Object existence check before marking upload as complete

## Remaining TODOs
- [ ] P1: Thumbnail generation for images and videos (extract first frame for video, resize to 320px width)
- [ ] P1: Clean up orphaned uploads (pending status older than 24h — file never uploaded or never completed)
- [ ] P2: Content-type verification after upload (don't trust client MIME type)
- [ ] P2: Virus/malware scanning before marking upload complete
- [ ] P2: CDN integration (CloudFront) for download URLs in production
- [ ] P2: Integration tests with MinIO test container

## Test Coverage
- 20 tests across 3 modules:
  - models.rs: 10 tests (validate_upload for each media type OK, image/video too large, unsupported type, zero size, negative size)
  - error.rs: 7 tests (all MediaError variants map correctly to AppError with proper status codes and error types)
  - storage.rs: 4 tests (generate_storage_key with extension, no extension, multiple dots, empty extension)
