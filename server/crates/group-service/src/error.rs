//! Group service error types

use messenger_common::AppError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum GroupError {
    #[error("group not found")]
    NotFound,

    #[error("forbidden: {0}")]
    Forbidden(String),

    #[error("validation: {0}")]
    Validation(String),

    #[error("member already exists")]
    AlreadyMember,

    #[error("not a member")]
    NotMember,

    #[error("rate limited")]
    RateLimited,

    #[error("database: {0}")]
    Database(String),

    #[error("scylla: {0}")]
    Scylla(String),
}

impl From<GroupError> for AppError {
    fn from(err: GroupError) -> Self {
        match err {
            GroupError::NotFound => AppError::NotFound(err.to_string()),
            GroupError::Forbidden(msg) => AppError::Forbidden(msg),
            GroupError::Validation(msg) => AppError::Validation(msg),
            GroupError::AlreadyMember => AppError::Conflict(err.to_string()),
            GroupError::NotMember => AppError::NotFound(err.to_string()),
            GroupError::RateLimited => {
                AppError::Validation("rate limited: too many group creations".to_string())
            }
            GroupError::Database(msg) => AppError::Database(msg),
            GroupError::Scylla(msg) => AppError::Database(msg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_not_found_maps_to_app_not_found() {
        let err: AppError = GroupError::NotFound.into();
        assert_eq!(err.status_code(), 404);
        assert_eq!(err.error_type(), "not_found");
    }

    #[test]
    fn test_forbidden_maps_to_app_forbidden() {
        let err: AppError = GroupError::Forbidden("not allowed".to_string()).into();
        assert_eq!(err.status_code(), 403);
        assert_eq!(err.error_type(), "forbidden");
    }

    #[test]
    fn test_already_member_maps_to_app_conflict() {
        let err: AppError = GroupError::AlreadyMember.into();
        assert_eq!(err.status_code(), 409);
        assert_eq!(err.error_type(), "conflict");
    }

    #[test]
    fn test_validation_maps_to_app_validation() {
        let err: AppError = GroupError::Validation("bad input".to_string()).into();
        assert_eq!(err.status_code(), 400);
        assert_eq!(err.error_type(), "validation_error");
    }

    #[test]
    fn test_not_member_maps_to_app_not_found() {
        let err: AppError = GroupError::NotMember.into();
        assert_eq!(err.status_code(), 404);
    }

    #[test]
    fn test_rate_limited_maps_to_app_validation() {
        let err: AppError = GroupError::RateLimited.into();
        assert_eq!(err.status_code(), 400);
    }

    #[test]
    fn test_database_maps_to_app_database() {
        let err: AppError = GroupError::Database("connection failed".to_string()).into();
        assert_eq!(err.status_code(), 500);
        assert_eq!(err.error_type(), "database_error");
    }

    #[test]
    fn test_scylla_maps_to_app_database() {
        let err: AppError = GroupError::Scylla("timeout".to_string()).into();
        assert_eq!(err.status_code(), 500);
        assert_eq!(err.error_type(), "database_error");
    }
}
