//! HTTP routes for authentication endpoints

use crate::{
    models::{
        CheckNicknameRequest, CheckNicknameResponse, LoginRequest, RefreshRequest, RefreshResponse,
        RegisterRequest, RegisterResponse, VerifyRequest, VerifyResponse,
    },
    service::AuthService,
};
use axum::{extract::State, routing::post, Json, Router};
use messenger_common::AppError;
use std::sync::Arc;

/// Create authentication routes (public, no JWT required)
pub fn auth_routes(service: Arc<AuthService>) -> Router {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/verify", post(verify))
        .route("/auth/refresh", post(refresh))
        .route("/auth/login", post(login))
        .route("/auth/check-nickname", post(check_nickname))
        .with_state(service)
}

/// POST /auth/register - Request OTP for phone number
async fn register(
    State(service): State<Arc<AuthService>>,
    Json(req): Json<RegisterRequest>,
) -> Result<Json<RegisterResponse>, AppError> {
    let response = service.register(&req.phone_number).await?;
    Ok(Json(response))
}

/// POST /auth/verify - Verify OTP and get tokens
async fn verify(
    State(service): State<Arc<AuthService>>,
    Json(req): Json<VerifyRequest>,
) -> Result<Json<VerifyResponse>, AppError> {
    let response = service
        .verify(
            &req.phone_number,
            &req.otp_code,
            req.device_name,
            req.platform,
            req.push_token,
        )
        .await?;
    Ok(Json(response))
}

/// POST /auth/refresh - Refresh access token
async fn refresh(
    State(service): State<Arc<AuthService>>,
    Json(req): Json<RefreshRequest>,
) -> Result<Json<RefreshResponse>, AppError> {
    let response = service.refresh(&req.refresh_token).await?;
    Ok(Json(response))
}

/// POST /auth/login - Login with email/nickname + password
async fn login(
    State(service): State<Arc<AuthService>>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<VerifyResponse>, AppError> {
    let response = service
        .login(
            &req.identifier,
            &req.password,
            req.device_name,
            req.platform,
        )
        .await?;
    Ok(Json(response))
}

/// POST /auth/check-nickname - Check nickname availability
async fn check_nickname(
    State(service): State<Arc<AuthService>>,
    Json(req): Json<CheckNicknameRequest>,
) -> Result<Json<CheckNicknameResponse>, AppError> {
    let response = service.check_nickname(&req.nickname).await?;
    Ok(Json(response))
}
