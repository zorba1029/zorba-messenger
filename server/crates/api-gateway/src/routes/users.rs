//! User profile routes

use crate::state::AppState;
use axum::{extract::State, http::Extensions, routing::get, Json, Router};
use messenger_common::{AppError, UserId};
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Serialize)]
pub struct UserProfile {
    pub id: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status_message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status_message: Option<String>,
}

/// User routes
pub fn user_routes() -> Router<AppState> {
    Router::new().route("/users/me", get(get_profile).put(update_profile))
}

/// GET /api/v1/users/me
async fn get_profile(
    State(state): State<AppState>,
    extensions: Extensions,
) -> Result<Json<UserProfile>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let row =
        sqlx::query("SELECT id, display_name, avatar_url, status_message FROM users WHERE id = $1")
            .bind(user_id.0)
            .fetch_optional(&state.auth_service.pg_pool)
            .await
            .map_err(|e| AppError::Database(format!("failed to query user: {}", e)))?
            .ok_or_else(|| AppError::NotFound("user not found".to_string()))?;

    Ok(Json(UserProfile {
        id: user_id.to_string(),
        display_name: row.get("display_name"),
        avatar_url: row.get("avatar_url"),
        status_message: row.get("status_message"),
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
         RETURNING id, display_name, avatar_url, status_message",
    )
    .bind(user_id.0)
    .bind(&req.display_name)
    .bind(&req.avatar_url)
    .bind(&req.status_message)
    .fetch_optional(&state.auth_service.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to update user: {}", e)))?
    .ok_or_else(|| AppError::NotFound("user not found".to_string()))?;

    Ok(Json(UserProfile {
        id: user_id.to_string(),
        display_name: row.get("display_name"),
        avatar_url: row.get("avatar_url"),
        status_message: row.get("status_message"),
    }))
}
