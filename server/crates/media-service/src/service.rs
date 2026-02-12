//! Media service business logic

use crate::error::MediaError;
use crate::models::{
    validate_upload, CompleteUploadResponse, InitiateUploadRequest, InitiateUploadResponse,
    MediaMetadataResponse, MediaUpload,
};
use crate::storage::StorageService;
use crate::{db, storage};
use chrono::Utc;
use messenger_common::{ConversationId, UserId};
use sqlx::PgPool;

pub struct MediaService {
    pg_pool: PgPool,
    storage: StorageService,
}

impl MediaService {
    pub fn new(pg_pool: PgPool, storage: StorageService) -> Self {
        Self { pg_pool, storage }
    }

    /// Start a new upload: validate, create DB record, return presigned PUT URL.
    pub async fn initiate_upload(
        &self,
        user_id: UserId,
        req: InitiateUploadRequest,
    ) -> Result<InitiateUploadResponse, MediaError> {
        validate_upload(&req.mime_type, req.size_bytes)?;

        let upload_id = uuid::Uuid::now_v7();
        let storage_key = storage::StorageService::generate_storage_key(
            &user_id.0.to_string(),
            &upload_id.to_string(),
            &req.filename,
        );

        let conversation_id = req
            .conversation_id
            .as_deref()
            .map(|s| {
                uuid::Uuid::parse_str(s)
                    .map(ConversationId)
                    .map_err(|e| MediaError::Validation(format!("invalid conversation_id: {}", e)))
            })
            .transpose()?;

        let upload = MediaUpload {
            id: upload_id,
            user_id,
            conversation_id,
            filename: req.filename,
            mime_type: req.mime_type.clone(),
            size_bytes: req.size_bytes,
            storage_key: storage_key.clone(),
            thumbnail_key: None,
            status: "pending".to_string(),
            width: None,
            height: None,
            duration_seconds: None,
            metadata: serde_json::Value::Object(serde_json::Map::new()),
            created_at: Utc::now(),
            completed_at: None,
        };

        db::create_upload(&self.pg_pool, &upload).await?;

        let upload_url = self
            .storage
            .generate_presigned_upload_url(&storage_key, &req.mime_type)
            .await?;

        let expires_at = Utc::now().timestamp() + 3600;

        Ok(InitiateUploadResponse {
            upload_id: upload_id.to_string(),
            upload_url,
            expires_at,
        })
    }

    /// Complete an upload: verify ownership, check S3, update DB, return download URL.
    pub async fn complete_upload(
        &self,
        user_id: UserId,
        upload_id: uuid::Uuid,
    ) -> Result<CompleteUploadResponse, MediaError> {
        let upload = db::get_upload(&self.pg_pool, upload_id)
            .await?
            .ok_or(MediaError::NotFound)?;

        if upload.user_id != user_id {
            return Err(MediaError::NotFound);
        }

        if upload.status != "pending" {
            return Err(MediaError::InvalidState);
        }

        if !self.storage.object_exists(&upload.storage_key).await? {
            return Err(MediaError::Validation("file not uploaded yet".to_string()));
        }

        let completed = db::complete_upload(&self.pg_pool, upload_id).await?;

        let media_url = self
            .storage
            .generate_presigned_download_url(&completed.storage_key)
            .await?;

        let thumbnail_url = match &completed.thumbnail_key {
            Some(key) => Some(self.storage.generate_presigned_download_url(key).await?),
            None => None,
        };

        Ok(CompleteUploadResponse {
            upload_id: completed.id.to_string(),
            media_url,
            thumbnail_url,
            mime_type: completed.mime_type,
            size_bytes: completed.size_bytes,
        })
    }

    /// Get metadata and a download URL for a completed upload.
    pub async fn get_download_url(
        &self,
        upload_id: uuid::Uuid,
    ) -> Result<MediaMetadataResponse, MediaError> {
        let upload = db::get_upload(&self.pg_pool, upload_id)
            .await?
            .ok_or(MediaError::NotFound)?;

        if upload.status != "completed" {
            return Err(MediaError::InvalidState);
        }

        let url = self
            .storage
            .generate_presigned_download_url(&upload.storage_key)
            .await?;

        Ok(MediaMetadataResponse {
            upload_id: upload.id.to_string(),
            url,
            filename: upload.filename,
            mime_type: upload.mime_type,
            size_bytes: upload.size_bytes,
        })
    }
}
