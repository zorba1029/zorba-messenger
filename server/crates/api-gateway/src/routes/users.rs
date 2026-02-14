//! User profile routes

use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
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
    pub phone_masked: Option<String>,
    pub email_masked: Option<String>,
    pub registration_complete: bool,
}

#[derive(Debug, Serialize)]
pub struct PublicUserProfile {
    pub id: String,
    pub display_name: Option<String>,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub phone_masked: Option<String>,
    pub email_masked: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status_message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchUsersQuery {
    pub q: String,
    pub limit: Option<i64>,
}

/// User routes
pub fn user_routes() -> Router<AppState> {
    Router::new()
        .route("/users/me", get(get_profile).put(update_profile))
        .route("/users/me/settings", get(get_settings).put(update_settings))
        .route("/users/search", get(search_users))
        .route("/users/{id}", get(get_user_by_id))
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
        "SELECT id, display_name, nickname, avatar_url, status_message, phone_masked, email_masked, registration_complete FROM users WHERE id = $1",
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
        phone_masked: row.get("phone_masked"),
        email_masked: row.get("email_masked"),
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
         RETURNING id, display_name, nickname, avatar_url, status_message, phone_masked, email_masked, registration_complete",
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
        phone_masked: row.get("phone_masked"),
        email_masked: row.get("email_masked"),
        registration_complete: row.get("registration_complete"),
    }))
}

/// GET /api/v1/users/:id — get public profile by user ID
async fn get_user_by_id(
    State(state): State<AppState>,
    _extensions: Extensions,
    Path(id): Path<String>,
) -> Result<Json<PublicUserProfile>, AppError> {
    let user_id: uuid::Uuid = id
        .parse()
        .map_err(|_| AppError::Validation("invalid user ID".to_string()))?;

    let row = sqlx::query(
        "SELECT id, display_name, nickname, avatar_url, phone_masked, email_masked FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to query user: {}", e)))?
    .ok_or_else(|| AppError::NotFound("user not found".to_string()))?;

    Ok(Json(PublicUserProfile {
        id: user_id.to_string(),
        display_name: row.get("display_name"),
        nickname: row.get("nickname"),
        avatar_url: row.get("avatar_url"),
        phone_masked: row.get("phone_masked"),
        email_masked: row.get("email_masked"),
    }))
}

/// GET /api/v1/users/search?q=&limit= — search users by nickname prefix
async fn search_users(
    State(state): State<AppState>,
    _extensions: Extensions,
    Query(query): Query<SearchUsersQuery>,
) -> Result<Json<Vec<PublicUserProfile>>, AppError> {
    let q = query.q.trim().to_lowercase();
    if q.len() < 2 {
        return Err(AppError::Validation(
            "search query must be at least 2 characters".to_string(),
        ));
    }

    let limit = query.limit.unwrap_or(10).clamp(1, 20);

    let rows = sqlx::query(
        "SELECT id, display_name, nickname, avatar_url, phone_masked, email_masked
         FROM users
         WHERE nickname LIKE $1 AND registration_complete = TRUE
         LIMIT $2",
    )
    .bind(format!("{}%", q))
    .bind(limit)
    .fetch_all(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to search users: {}", e)))?;

    let users = rows
        .iter()
        .map(|row| {
            let id: uuid::Uuid = row.get("id");
            PublicUserProfile {
                id: id.to_string(),
                display_name: row.get("display_name"),
                nickname: row.get("nickname"),
                avatar_url: row.get("avatar_url"),
                phone_masked: row.get("phone_masked"),
                email_masked: row.get("email_masked"),
            }
        })
        .collect();

    Ok(Json(users))
}

// --- Settings ---

#[derive(Debug, Serialize, Deserialize)]
pub struct UserSettings {
    pub theme: String,
    pub language: String,
    pub notification_sound: bool,
    pub notification_preview: bool,
    pub send_read_receipts: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsRequest {
    pub theme: Option<String>,
    pub language: Option<String>,
    pub notification_sound: Option<bool>,
    pub notification_preview: Option<bool>,
    pub send_read_receipts: Option<bool>,
}

/// GET /api/v1/users/me/settings
async fn get_settings(
    State(state): State<AppState>,
    extensions: Extensions,
) -> Result<Json<UserSettings>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    // Try to fetch existing settings, or return defaults
    let row = sqlx::query(
        "SELECT theme, language, notification_sound, notification_preview, send_read_receipts
         FROM user_settings WHERE user_id = $1",
    )
    .bind(user_id.0)
    .fetch_optional(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to query settings: {}", e)))?;

    match row {
        Some(row) => Ok(Json(UserSettings {
            theme: row.get("theme"),
            language: row.get("language"),
            notification_sound: row.get("notification_sound"),
            notification_preview: row.get("notification_preview"),
            send_read_receipts: row.get("send_read_receipts"),
        })),
        None => Ok(Json(UserSettings {
            theme: "system".to_string(),
            language: "en".to_string(),
            notification_sound: true,
            notification_preview: true,
            send_read_receipts: true,
        })),
    }
}

/// PUT /api/v1/users/me/settings
async fn update_settings(
    State(state): State<AppState>,
    extensions: Extensions,
    Json(req): Json<UpdateSettingsRequest>,
) -> Result<Json<UserSettings>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    // Validate theme value if provided
    if let Some(ref theme) = req.theme {
        if !["system", "light", "dark"].contains(&theme.as_str()) {
            return Err(AppError::Validation(
                "theme must be 'system', 'light', or 'dark'".to_string(),
            ));
        }
    }

    let row = sqlx::query(
        "INSERT INTO user_settings (user_id, theme, language, notification_sound, notification_preview, send_read_receipts)
         VALUES ($1, COALESCE($2, 'system'), COALESCE($3, 'en'), COALESCE($4, TRUE), COALESCE($5, TRUE), COALESCE($6, TRUE))
         ON CONFLICT (user_id) DO UPDATE SET
            theme = COALESCE($2, user_settings.theme),
            language = COALESCE($3, user_settings.language),
            notification_sound = COALESCE($4, user_settings.notification_sound),
            notification_preview = COALESCE($5, user_settings.notification_preview),
            send_read_receipts = COALESCE($6, user_settings.send_read_receipts),
            updated_at = NOW()
         RETURNING theme, language, notification_sound, notification_preview, send_read_receipts",
    )
    .bind(user_id.0)
    .bind(&req.theme)
    .bind(&req.language)
    .bind(req.notification_sound)
    .bind(req.notification_preview)
    .bind(req.send_read_receipts)
    .fetch_one(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to update settings: {}", e)))?;

    Ok(Json(UserSettings {
        theme: row.get("theme"),
        language: row.get("language"),
        notification_sound: row.get("notification_sound"),
        notification_preview: row.get("notification_preview"),
        send_read_receipts: row.get("send_read_receipts"),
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
