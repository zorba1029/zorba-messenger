//! User profile routes

use crate::state::AppState;
use axum::{
    extract::State,
    http::Extensions,
    routing::{get, post},
    Json, Router,
};
use messenger_common::{AppError, UserId};
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Serialize)]
pub struct UserProfile {
    pub id: String,
    pub display_name: Option<String>,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub status_message: Option<String>,
    pub registration_complete: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status_message: Option<String>,
}

/// User routes
pub fn user_routes() -> Router<AppState> {
    Router::new()
        .route("/users/me", get(get_profile).put(update_profile))
        .route("/auth/complete-registration", post(complete_registration))
}

/// GET /api/v1/users/me
async fn get_profile(
    State(state): State<AppState>,
    extensions: Extensions,
) -> Result<Json<UserProfile>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let row = sqlx::query(
        "SELECT id, display_name, nickname, avatar_url, status_message, registration_complete FROM users WHERE id = $1",
    )
    .bind(user_id.0)
    .fetch_optional(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to query user: {}", e)))?
    .ok_or_else(|| AppError::NotFound("user not found".to_string()))?;

    Ok(Json(UserProfile {
        id: user_id.to_string(),
        display_name: row.get("display_name"),
        nickname: row.get("nickname"),
        avatar_url: row.get("avatar_url"),
        status_message: row.get("status_message"),
        registration_complete: row.get("registration_complete"),
    }))
}

/// PUT /api/v1/users/me
async fn update_profile(
    State(state): State<AppState>,
    extensions: Extensions,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<UserProfile>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let row = sqlx::query(
        "UPDATE users SET
            display_name = COALESCE($2, display_name),
            avatar_url = COALESCE($3, avatar_url),
            status_message = COALESCE($4, status_message),
            updated_at = NOW()
         WHERE id = $1
         RETURNING id, display_name, nickname, avatar_url, status_message, registration_complete",
    )
    .bind(user_id.0)
    .bind(&req.display_name)
    .bind(&req.avatar_url)
    .bind(&req.status_message)
    .fetch_optional(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to update user: {}", e)))?
    .ok_or_else(|| AppError::NotFound("user not found".to_string()))?;

    Ok(Json(UserProfile {
        id: user_id.to_string(),
        display_name: row.get("display_name"),
        nickname: row.get("nickname"),
        avatar_url: row.get("avatar_url"),
        status_message: row.get("status_message"),
        registration_complete: row.get("registration_complete"),
    }))
}

/// POST /api/v1/auth/complete-registration - Complete registration with nickname + password
async fn complete_registration(
    State(state): State<AppState>,
    extensions: Extensions,
    Json(req): Json<messenger_auth_service::models::CompleteRegistrationRequest>,
) -> Result<Json<messenger_auth_service::models::CompleteRegistrationResponse>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let response = state
        .auth_service
        .complete_registration(
            *user_id,
            &req.nickname,
            &req.password,
            req.email.as_deref(),
            req.display_name.as_deref(),
        )
        .await?;

    Ok(Json(response))
}
