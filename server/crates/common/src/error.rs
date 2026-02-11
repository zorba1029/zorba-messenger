//! Application error types with HTTP response integration

use crate::id::EventId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Application error types
#[derive(Error, Debug)]
pub enum AppError {
    #[error("not found: {0}")]
    NotFound(String),

    #[error("unauthorized: {0}")]
    Unauthorized(String),

    #[error("forbidden: {0}")]
    Forbidden(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("internal error: {0}")]
    Internal(#[from] anyhow::Error),

    #[error("database error: {0}")]
    Database(String),

    #[error("kafka error: {0}")]
    Kafka(String),

    #[error("redis error: {0}")]
    Redis(String),
}

/// JSON error response body
#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
    pub message: String,
    pub trace_id: String,
}

impl AppError {
    /// Convert error to HTTP status code
    pub fn status_code(&self) -> u16 {
        match self {
            AppError::NotFound(_) => 404,
            AppError::Unauthorized(_) => 401,
            AppError::Forbidden(_) => 403,
            AppError::Validation(_) => 400,
            AppError::Conflict(_) => 409,
            AppError::Internal(_) => 500,
            AppError::Database(_) => 500,
            AppError::Kafka(_) => 500,
            AppError::Redis(_) => 500,
        }
    }

    /// Get error type name
    pub fn error_type(&self) -> &'static str {
        match self {
            AppError::NotFound(_) => "not_found",
            AppError::Unauthorized(_) => "unauthorized",
            AppError::Forbidden(_) => "forbidden",
            AppError::Validation(_) => "validation_error",
            AppError::Conflict(_) => "conflict",
            AppError::Internal(_) => "internal_error",
            AppError::Database(_) => "database_error",
            AppError::Kafka(_) => "kafka_error",
            AppError::Redis(_) => "redis_error",
        }
    }

    /// Create error response with trace ID
    pub fn to_response(&self) -> ErrorResponse {
        ErrorResponse {
            error: self.error_type().to_string(),
            message: self.to_string(),
            trace_id: EventId::new().to_string(),
        }
    }
}

// Implement conversions from common error types
impl From<uuid::Error> for AppError {
    fn from(err: uuid::Error) -> Self {
        AppError::Validation(format!("invalid UUID: {}", err))
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::Internal(err.into())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::Validation(format!("JSON error: {}", err))
    }
}

impl From<config::ConfigError> for AppError {
    fn from(err: config::ConfigError) -> Self {
        AppError::Internal(anyhow::anyhow!("config error: {}", err))
    }
}

// Axum IntoResponse implementation (requires axum dependency)
#[cfg(feature = "axum")]
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};

#[cfg(feature = "axum")]
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status =
            StatusCode::from_u16(self.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = Json(self.to_response());
        (status, body).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_status_codes() {
        assert_eq!(AppError::NotFound("test".into()).status_code(), 404);
        assert_eq!(AppError::Unauthorized("test".into()).status_code(), 401);
        assert_eq!(AppError::Forbidden("test".into()).status_code(), 403);
        assert_eq!(AppError::Validation("test".into()).status_code(), 400);
        assert_eq!(AppError::Conflict("test".into()).status_code(), 409);
        assert_eq!(
            AppError::Internal(anyhow::anyhow!("test")).status_code(),
            500
        );
    }

    #[test]
    fn test_error_types() {
        assert_eq!(AppError::NotFound("test".into()).error_type(), "not_found");
        assert_eq!(
            AppError::Unauthorized("test".into()).error_type(),
            "unauthorized"
        );
        assert_eq!(
            AppError::Validation("test".into()).error_type(),
            "validation_error"
        );
    }

    #[test]
    fn test_error_response() {
        let err = AppError::NotFound("user not found".into());
        let resp = err.to_response();

        assert_eq!(resp.error, "not_found");
        assert_eq!(resp.message, "not found: user not found");
        assert_eq!(resp.trace_id.len(), 36); // UUID length
    }

    #[test]
    fn test_error_response_serialization() {
        let err = AppError::Validation("invalid input".into());
        let resp = err.to_response();

        let json = serde_json::to_string(&resp).expect("Failed to serialize");
        let parsed: ErrorResponse = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(parsed.error, resp.error);
        assert_eq!(parsed.message, resp.message);
        assert_eq!(parsed.trace_id, resp.trace_id);
    }

    #[test]
    fn test_from_uuid_error() {
        let uuid_err = uuid::Uuid::parse_str("invalid");
        assert!(uuid_err.is_err());

        let app_err = AppError::from(uuid_err.unwrap_err());
        assert!(matches!(app_err, AppError::Validation(_)));
        assert_eq!(app_err.status_code(), 400);
    }
}
