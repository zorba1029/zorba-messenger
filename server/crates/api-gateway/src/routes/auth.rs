//! Authentication routes - delegates to auth-service

use axum::{routing::post, Json, Router};
use messenger_auth_service::models::{
    RefreshRequest, RefreshResponse, RegisterRequest, RegisterResponse, VerifyRequest,
    VerifyResponse,
};
use messenger_common::AppError;

/// Auth routes
pub fn auth_routes() -> Router {
    // For now, return empty router since we need to wire up auth service
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/verify", post(verify))
        .route("/auth/refresh", post(refresh))
}

/// POST /api/v1/auth/register
async fn register(Json(_req): Json<RegisterRequest>) -> Result<Json<RegisterResponse>, AppError> {
    // TODO: Get auth service from app state
    // For now, return error
    Err(AppError::Internal(anyhow::anyhow!(
        "auth service not initialized"
    )))
}

/// POST /api/v1/auth/verify
async fn verify(Json(_req): Json<VerifyRequest>) -> Result<Json<VerifyResponse>, AppError> {
    Err(AppError::Internal(anyhow::anyhow!(
        "auth service not initialized"
    )))
}

/// POST /api/v1/auth/refresh
async fn refresh(Json(_req): Json<RefreshRequest>) -> Result<Json<RefreshResponse>, AppError> {
    Err(AppError::Internal(anyhow::anyhow!(
        "auth service not initialized"
    )))
}
