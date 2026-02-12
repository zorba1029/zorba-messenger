//! Media service error types

use messenger_common::AppError;
use thiserror::Error;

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

    #[error("upload not in expected state")]
    InvalidState,

    #[error("storage: {0}")]
    Storage(String),

    #[error("database: {0}")]
    Database(String),
}

impl From<MediaError> for AppError {
    fn from(err: MediaError) -> Self {
        match err {
            MediaError::NotFound => AppError::NotFound(err.to_string()),
            MediaError::Validation(msg) => AppError::Validation(msg),
            MediaError::FileTooLarge { .. } => AppError::Validation(err.to_string()),
            MediaError::UnsupportedType(_) => AppError::Validation(err.to_string()),
            MediaError::InvalidState => AppError::Validation(err.to_string()),
            MediaError::Storage(msg) => AppError::Database(msg),
            MediaError::Database(msg) => AppError::Database(msg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_not_found_maps_to_app_not_found() {
        let err: AppError = MediaError::NotFound.into();
        assert_eq!(err.status_code(), 404);
        assert_eq!(err.error_type(), "not_found");
    }

    #[test]
    fn test_validation_maps_to_app_validation() {
        let err: AppError = MediaError::Validation("bad input".to_string()).into();
        assert_eq!(err.status_code(), 400);
        assert_eq!(err.error_type(), "validation_error");
    }

    #[test]
    fn test_file_too_large_maps_to_app_validation() {
        let err: AppError = MediaError::FileTooLarge { max_bytes: 1024 }.into();
        assert_eq!(err.status_code(), 400);
        assert_eq!(err.error_type(), "validation_error");
    }

    #[test]
    fn test_unsupported_type_maps_to_app_validation() {
        let err: AppError = MediaError::UnsupportedType("text/plain".to_string()).into();
        assert_eq!(err.status_code(), 400);
        assert_eq!(err.error_type(), "validation_error");
    }

    #[test]
    fn test_invalid_state_maps_to_app_validation() {
        let err: AppError = MediaError::InvalidState.into();
        assert_eq!(err.status_code(), 400);
        assert_eq!(err.error_type(), "validation_error");
    }

    #[test]
    fn test_storage_maps_to_app_database() {
        let err: AppError = MediaError::Storage("connection failed".to_string()).into();
        assert_eq!(err.status_code(), 500);
        assert_eq!(err.error_type(), "database_error");
    }

    #[test]
    fn test_database_maps_to_app_database() {
        let err: AppError = MediaError::Database("timeout".to_string()).into();
        assert_eq!(err.status_code(), 500);
        assert_eq!(err.error_type(), "database_error");
    }
}
