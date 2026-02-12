//! Media service data models and validation

use crate::error::MediaError;
use chrono::{DateTime, Utc};
use messenger_common::{ConversationId, UserId};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// -- Size limits --

pub const MAX_IMAGE_SIZE: i64 = 20 * 1024 * 1024; // 20MB
pub const MAX_VIDEO_SIZE: i64 = 100 * 1024 * 1024; // 100MB
pub const MAX_AUDIO_SIZE: i64 = 20 * 1024 * 1024; // 20MB
pub const MAX_DOCUMENT_SIZE: i64 = 100 * 1024 * 1024; // 100MB

// -- Allowed MIME types --

pub const ALLOWED_IMAGE_TYPES: &[&str] = &["image/jpeg", "image/png", "image/gif", "image/webp"];
pub const ALLOWED_VIDEO_TYPES: &[&str] = &["video/mp4", "video/quicktime", "video/webm"];
pub const ALLOWED_AUDIO_TYPES: &[&str] = &["audio/aac", "audio/mpeg", "audio/ogg", "audio/opus"];
pub const ALLOWED_DOCUMENT_TYPES: &[&str] = &[
    "application/pdf",
    "application/zip",
    "application/msword",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
];

// -- Database model --

/// Mirrors the `media_uploads` PostgreSQL table
#[derive(Debug, Clone)]
pub struct MediaUpload {
    pub id: Uuid,
    pub user_id: UserId,
    pub conversation_id: Option<ConversationId>,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub storage_key: String,
    pub thumbnail_key: Option<String>,
    pub status: String,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_seconds: Option<i32>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

// -- API request/response types --

#[derive(Debug, Deserialize)]
pub struct InitiateUploadRequest {
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub conversation_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct InitiateUploadResponse {
    pub upload_id: String,
    pub upload_url: String,
    pub expires_at: i64,
}

#[derive(Debug, Serialize)]
pub struct CompleteUploadResponse {
    pub upload_id: String,
    pub media_url: String,
    pub thumbnail_url: Option<String>,
    pub mime_type: String,
    pub size_bytes: i64,
}

#[derive(Debug, Serialize)]
pub struct MediaMetadataResponse {
    pub upload_id: String,
    pub url: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
}

// -- Validation --

/// Validate that a file's MIME type is allowed and size is within limits.
pub fn validate_upload(mime_type: &str, size_bytes: i64) -> Result<(), MediaError> {
    let max = max_size_for_type(mime_type)?;
    if size_bytes > max {
        return Err(MediaError::FileTooLarge { max_bytes: max });
    }
    if size_bytes <= 0 {
        return Err(MediaError::Validation(
            "size_bytes must be positive".to_string(),
        ));
    }
    Ok(())
}

fn max_size_for_type(mime_type: &str) -> Result<i64, MediaError> {
    if ALLOWED_IMAGE_TYPES.contains(&mime_type) {
        return Ok(MAX_IMAGE_SIZE);
    }
    if ALLOWED_VIDEO_TYPES.contains(&mime_type) {
        return Ok(MAX_VIDEO_SIZE);
    }
    if ALLOWED_AUDIO_TYPES.contains(&mime_type) {
        return Ok(MAX_AUDIO_SIZE);
    }
    if ALLOWED_DOCUMENT_TYPES.contains(&mime_type) {
        return Ok(MAX_DOCUMENT_SIZE);
    }
    Err(MediaError::UnsupportedType(mime_type.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_upload_image_ok() {
        assert!(validate_upload("image/jpeg", 1024).is_ok());
        assert!(validate_upload("image/png", MAX_IMAGE_SIZE).is_ok());
        assert!(validate_upload("image/gif", 100).is_ok());
        assert!(validate_upload("image/webp", 500_000).is_ok());
    }

    #[test]
    fn test_validate_upload_video_ok() {
        assert!(validate_upload("video/mp4", 50 * 1024 * 1024).is_ok());
        assert!(validate_upload("video/quicktime", MAX_VIDEO_SIZE).is_ok());
        assert!(validate_upload("video/webm", 1024).is_ok());
    }

    #[test]
    fn test_validate_upload_audio_ok() {
        assert!(validate_upload("audio/aac", 1024).is_ok());
        assert!(validate_upload("audio/mpeg", MAX_AUDIO_SIZE).is_ok());
        assert!(validate_upload("audio/ogg", 5_000_000).is_ok());
        assert!(validate_upload("audio/opus", 1024).is_ok());
    }

    #[test]
    fn test_validate_upload_document_ok() {
        assert!(validate_upload("application/pdf", 1024).is_ok());
        assert!(validate_upload("application/zip", MAX_DOCUMENT_SIZE).is_ok());
    }

    #[test]
    fn test_validate_upload_image_too_large() {
        let result = validate_upload("image/jpeg", MAX_IMAGE_SIZE + 1);
        assert!(result.is_err());
        match result.unwrap_err() {
            MediaError::FileTooLarge { max_bytes } => {
                assert_eq!(max_bytes, MAX_IMAGE_SIZE);
            }
            other => panic!("expected FileTooLarge, got: {:?}", other),
        }
    }

    #[test]
    fn test_validate_upload_video_too_large() {
        let result = validate_upload("video/mp4", MAX_VIDEO_SIZE + 1);
        assert!(result.is_err());
        match result.unwrap_err() {
            MediaError::FileTooLarge { max_bytes } => {
                assert_eq!(max_bytes, MAX_VIDEO_SIZE);
            }
            other => panic!("expected FileTooLarge, got: {:?}", other),
        }
    }

    #[test]
    fn test_validate_upload_unsupported_type() {
        let result = validate_upload("text/plain", 100);
        assert!(result.is_err());
        match result.unwrap_err() {
            MediaError::UnsupportedType(t) => assert_eq!(t, "text/plain"),
            other => panic!("expected UnsupportedType, got: {:?}", other),
        }
    }

    #[test]
    fn test_validate_upload_zero_size() {
        let result = validate_upload("image/jpeg", 0);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), MediaError::Validation(_)));
    }

    #[test]
    fn test_validate_upload_negative_size() {
        let result = validate_upload("image/jpeg", -1);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), MediaError::Validation(_)));
    }
}
