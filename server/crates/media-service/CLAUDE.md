# server/crates/media-service/ — Media Upload, Processing & Delivery

## Current Status: 100% — Phase 4 Complete
- Presigned URL upload flow fully implemented (initiate -> upload -> complete)
- PostgreSQL CRUD for media_uploads table (migration: 006_create_media.sql)
- File validation (content type + size limits per media type)
- StorageService with aws-sdk-s3 (works with MinIO in dev, S3 in prod)
- Library crate — used as a dependency by api-gateway
- 20 passing tests

### What Exists
- `models.rs`: MediaUpload, MediaType, UploadStatus, InitiateUploadRequest/Response, CompleteUploadResponse, file validation logic — 10 tests
- `error.rs`: MediaError with 7 variants (NotFound, InvalidFileType, FileTooLarge, StorageError, DatabaseError, InvalidStatus, Unauthorized) + tests
- `db.rs`: PostgreSQL CRUD operations (create_upload, get_upload, update_status, list_by_user, delete)
- `storage.rs`: StorageService wrapping aws-sdk-s3 — presigned PUT/GET URL generation, object existence check, delete — tests
- `service.rs`: MediaService orchestrating the flow — initiate_upload (validate + DB + presigned URL), complete_upload (verify in storage + update DB), get_download_url (presigned GET), delete_media

## Purpose
Handle file uploads (images, videos, audio, documents), generate thumbnails, serve media. Uses MinIO (dev) / S3 (prod) for storage.

## Upload Flow (Presigned URL Pattern)
```
1. Client: POST /api/v1/media/upload { filename, content_type, size_bytes }
2. Server: Validate (size limit, allowed types) → generate presigned PUT URL
3. Server: Return { upload_id, presigned_url, expires_in: 3600 }
4. Client: PUT file directly to MinIO/S3 via presigned URL (server not in data path!)
5. Client: POST /api/v1/media/upload/{upload_id}/complete
6. Server: Verify file exists in storage → generate thumbnail (if image/video)
7. Server: Return { media_url, thumbnail_url, metadata }
8. Client: Send message with media_url attached
```

Why presigned URL? Server never handles raw file bytes → no memory pressure, scales independently.

## Storage Structure
```
bucket: messenger-media
prefix: {user_id}/{year}/{month}/
file:   {upload_id}.{extension}
thumb:  {upload_id}_thumb.{extension}

Example:
  messenger-media/01234.../2026/02/019abc..._original.jpg
  messenger-media/01234.../2026/02/019abc..._thumb.jpg
```

## Supported Types & Limits
```
Images:  jpg, png, gif, webp, heic    — max 20MB
Videos:  mp4, mov, webm               — max 100MB
Audio:   aac, mp3, ogg, opus          — max 20MB (voice message)
Files:   pdf, doc, xlsx, zip, etc.    — max 100MB
```

## Thumbnail Generation
- Images: Resize to max 320px width, JPEG 80% quality
- Videos: Extract first frame, resize to 320px
- Use `image` crate for image processing
- Run thumbnail generation as async background task (tokio::spawn)

## Voice Message
- Client records audio → opus encoding → upload
- Server stores and returns duration_seconds in metadata
- Waveform data can be generated client-side

## Link Preview (Server-Generated)
When message-router detects a URL in message text:
1. Fetch URL headers (og:title, og:description, og:image)
2. Store preview data as JSON in message record
3. Timeout: 3 seconds max fetch time
4. Cache previews in Redis (1 hour TTL)

## MinIO Local Config
```yaml
endpoint: http://localhost:9000
access_key: minioadmin
secret_key: minioadmin
bucket: messenger-media
region: us-east-1
```

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
axum = { workspace = true }
aws-sdk-s3 = "1"      # works with MinIO too (S3-compatible)
image = "0.25"         # thumbnail generation
reqwest = { version = "0.12", features = ["json"] }  # link preview fetch
scraper = "0.20"       # HTML parsing for og: tags
```

## IMPORTANT
- NEVER pass file bytes through the server — always use presigned URLs
- Validate content-type server-side after upload (don't trust client)
- Set max file size per type (reject oversized at presigned URL generation)
- All media URLs should be served via CDN in production (CloudFront)
- Clean up orphaned uploads (uploaded but never referenced in a message) via daily job
