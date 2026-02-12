//! S3/MinIO storage operations (presigned URLs)

use crate::error::MediaError;
use aws_sdk_s3::config::{Credentials, Region};
use aws_sdk_s3::presigning::PresigningConfig;
use aws_sdk_s3::Client;
use std::time::Duration;

pub struct StorageService {
    client: Client,
    bucket: String,
}

impl StorageService {
    /// Create a new storage service pointing at S3 or MinIO.
    pub fn new(
        endpoint: &str,
        bucket: &str,
        access_key: &str,
        secret_key: &str,
        region: &str,
    ) -> Result<Self, MediaError> {
        let creds = Credentials::new(access_key, secret_key, None, None, "config");
        let config = aws_sdk_s3::Config::builder()
            .endpoint_url(endpoint)
            .region(Region::new(region.to_string()))
            .credentials_provider(creds)
            .force_path_style(true) // Required for MinIO
            .behavior_version_latest()
            .build();
        let client = Client::from_conf(config);

        Ok(Self {
            client,
            bucket: bucket.to_string(),
        })
    }

    /// Generate a presigned PUT URL for client-side upload (1 hour expiry).
    pub async fn generate_presigned_upload_url(
        &self,
        key: &str,
        content_type: &str,
    ) -> Result<String, MediaError> {
        let presigning = PresigningConfig::expires_in(Duration::from_secs(3600))
            .map_err(|e| MediaError::Storage(format!("presigning config error: {}", e)))?;

        let presigned = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type(content_type)
            .presigned(presigning)
            .await
            .map_err(|e| MediaError::Storage(format!("failed to generate upload URL: {}", e)))?;

        Ok(presigned.uri().to_string())
    }

    /// Generate a presigned GET URL for download (24 hour expiry).
    pub async fn generate_presigned_download_url(&self, key: &str) -> Result<String, MediaError> {
        let presigning = PresigningConfig::expires_in(Duration::from_secs(86400))
            .map_err(|e| MediaError::Storage(format!("presigning config error: {}", e)))?;

        let presigned = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .presigned(presigning)
            .await
            .map_err(|e| MediaError::Storage(format!("failed to generate download URL: {}", e)))?;

        Ok(presigned.uri().to_string())
    }

    /// Check if an object exists in the bucket.
    pub async fn object_exists(&self, key: &str) -> Result<bool, MediaError> {
        match self
            .client
            .head_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
        {
            Ok(_) => Ok(true),
            Err(err) => {
                let service_err = err.into_service_error();
                if service_err.is_not_found() {
                    Ok(false)
                } else {
                    Err(MediaError::Storage(format!(
                        "failed to check object: {}",
                        service_err
                    )))
                }
            }
        }
    }

    /// Generate a storage key from user ID, upload ID, and filename.
    pub fn generate_storage_key(user_id: &str, upload_id: &str, filename: &str) -> String {
        let ext = filename
            .rfind('.')
            .map(|i| &filename[i + 1..])
            .filter(|e| !e.is_empty() && e.len() <= 10)
            .unwrap_or("bin");
        format!("{}/{}.{}", user_id, upload_id, ext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_storage_key_with_extension() {
        let key = StorageService::generate_storage_key("user1", "upload1", "photo.jpg");
        assert_eq!(key, "user1/upload1.jpg");
    }

    #[test]
    fn test_generate_storage_key_no_extension() {
        let key = StorageService::generate_storage_key("user1", "upload1", "noext");
        assert_eq!(key, "user1/upload1.bin");
    }

    #[test]
    fn test_generate_storage_key_multiple_dots() {
        let key = StorageService::generate_storage_key("user1", "upload1", "my.file.name.png");
        assert_eq!(key, "user1/upload1.png");
    }

    #[test]
    fn test_generate_storage_key_empty_extension() {
        let key = StorageService::generate_storage_key("user1", "upload1", "file.");
        assert_eq!(key, "user1/upload1.bin");
    }
}
