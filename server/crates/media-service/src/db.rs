//! PostgreSQL CRUD operations for media uploads

use crate::error::MediaError;
use crate::models::MediaUpload;
use messenger_common::UserId;
use sqlx::{PgPool, Row};

/// Insert a new media upload record
pub async fn create_upload(pool: &PgPool, upload: &MediaUpload) -> Result<MediaUpload, MediaError> {
    let row = sqlx::query(
        "INSERT INTO media_uploads (id, user_id, conversation_id, filename, mime_type, size_bytes, storage_key, thumbnail_key, status, width, height, duration_seconds, metadata, created_at, completed_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
         RETURNING id, user_id, conversation_id, filename, mime_type, size_bytes, storage_key, thumbnail_key, status, width, height, duration_seconds, metadata, created_at, completed_at",
    )
    .bind(upload.id)
    .bind(upload.user_id.0)
    .bind(upload.conversation_id.map(|c| c.0))
    .bind(&upload.filename)
    .bind(&upload.mime_type)
    .bind(upload.size_bytes)
    .bind(&upload.storage_key)
    .bind(&upload.thumbnail_key)
    .bind(&upload.status)
    .bind(upload.width)
    .bind(upload.height)
    .bind(upload.duration_seconds)
    .bind(&upload.metadata)
    .bind(upload.created_at)
    .bind(upload.completed_at)
    .fetch_one(pool)
    .await
    .map_err(|e| MediaError::Database(format!("failed to create upload: {}", e)))?;

    Ok(row_to_upload(&row))
}

/// Retrieve a media upload by ID
pub async fn get_upload(
    pool: &PgPool,
    upload_id: uuid::Uuid,
) -> Result<Option<MediaUpload>, MediaError> {
    let row = sqlx::query(
        "SELECT id, user_id, conversation_id, filename, mime_type, size_bytes, storage_key, thumbnail_key, status, width, height, duration_seconds, metadata, created_at, completed_at
         FROM media_uploads WHERE id = $1",
    )
    .bind(upload_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| MediaError::Database(format!("failed to get upload: {}", e)))?;

    Ok(row.map(|r| row_to_upload(&r)))
}

/// Mark an upload as completed (only if currently pending)
pub async fn complete_upload(
    pool: &PgPool,
    upload_id: uuid::Uuid,
) -> Result<MediaUpload, MediaError> {
    let row = sqlx::query(
        "UPDATE media_uploads SET status = 'completed', completed_at = NOW()
         WHERE id = $1 AND status = 'pending'
         RETURNING id, user_id, conversation_id, filename, mime_type, size_bytes, storage_key, thumbnail_key, status, width, height, duration_seconds, metadata, created_at, completed_at",
    )
    .bind(upload_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| MediaError::Database(format!("failed to complete upload: {}", e)))?
    .ok_or(MediaError::InvalidState)?;

    Ok(row_to_upload(&row))
}

/// List recent uploads for a user
pub async fn list_user_uploads(
    pool: &PgPool,
    user_id: UserId,
    limit: i32,
) -> Result<Vec<MediaUpload>, MediaError> {
    let rows = sqlx::query(
        "SELECT id, user_id, conversation_id, filename, mime_type, size_bytes, storage_key, thumbnail_key, status, width, height, duration_seconds, metadata, created_at, completed_at
         FROM media_uploads WHERE user_id = $1
         ORDER BY created_at DESC LIMIT $2",
    )
    .bind(user_id.0)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|e| MediaError::Database(format!("failed to list uploads: {}", e)))?;

    Ok(rows.iter().map(row_to_upload).collect())
}

// -- Row mapping helper --

fn row_to_upload(row: &sqlx::postgres::PgRow) -> MediaUpload {
    use messenger_common::ConversationId;

    MediaUpload {
        id: row.get("id"),
        user_id: UserId(row.get("user_id")),
        conversation_id: row
            .get::<Option<uuid::Uuid>, _>("conversation_id")
            .map(ConversationId),
        filename: row.get("filename"),
        mime_type: row.get("mime_type"),
        size_bytes: row.get("size_bytes"),
        storage_key: row.get("storage_key"),
        thumbnail_key: row.get("thumbnail_key"),
        status: row.get("status"),
        width: row.get("width"),
        height: row.get("height"),
        duration_seconds: row.get("duration_seconds"),
        metadata: row.get("metadata"),
        created_at: row.get("created_at"),
        completed_at: row.get("completed_at"),
    }
}
