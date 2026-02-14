//! Contact routes — PostgreSQL backed

use crate::state::AppState;
use axum::{
    extract::{Path, State},
    http::Extensions,
    routing::{delete, get, put},
    Json, Router,
};
use messenger_common::{AppError, UserId};
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Serialize)]
pub struct Contact {
    pub contact_id: String,
    pub display_name: Option<String>,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub phone_masked: Option<String>,
    pub email_masked: Option<String>,
    pub is_blocked: bool,
    pub created_at: Option<i64>,
}

/// Contact routes
pub fn contact_routes() -> Router<AppState> {
    Router::new()
        .route("/contacts", get(list_contacts).post(add_contact))
        .route(
            "/contacts/{contact_id}",
            delete(remove_contact).put(update_contact),
        )
        .route("/contacts/{contact_id}/block", put(block_contact))
}

/// GET /api/v1/contacts — list user's contacts with profiles
async fn list_contacts(
    State(state): State<AppState>,
    extensions: Extensions,
) -> Result<Json<Vec<Contact>>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let rows = sqlx::query(
        "SELECT c.contact_id, c.display_name AS custom_name, c.is_blocked, c.created_at,
                u.display_name, u.nickname, u.avatar_url, u.phone_masked, u.email_masked
         FROM contacts c
         JOIN users u ON u.id = c.contact_id
         WHERE c.user_id = $1
         ORDER BY c.created_at DESC",
    )
    .bind(user_id.0)
    .fetch_all(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to list contacts: {}", e)))?;

    let contacts: Vec<Contact> = rows
        .into_iter()
        .map(|row| {
            let custom_name: Option<String> = row.get("custom_name");
            let db_display_name: Option<String> = row.get("display_name");
            let created_at: Option<chrono::DateTime<chrono::Utc>> = row.get("created_at");
            Contact {
                contact_id: row.get::<uuid::Uuid, _>("contact_id").to_string(),
                display_name: custom_name.or(db_display_name),
                nickname: row.get("nickname"),
                avatar_url: row.get("avatar_url"),
                phone_masked: row.get("phone_masked"),
                email_masked: row.get("email_masked"),
                is_blocked: row.get("is_blocked"),
                created_at: created_at.map(|t| t.timestamp_millis()),
            }
        })
        .collect();

    Ok(Json(contacts))
}

#[derive(Debug, Deserialize)]
pub struct AddContactRequest {
    pub contact_id: String,
}

/// POST /api/v1/contacts — add a contact
async fn add_contact(
    State(state): State<AppState>,
    extensions: Extensions,
    Json(req): Json<AddContactRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let contact_id: uuid::Uuid = req
        .contact_id
        .parse()
        .map_err(|_| AppError::Validation("invalid contact_id".to_string()))?;

    if contact_id == user_id.0 {
        return Err(AppError::Validation(
            "cannot add yourself as a contact".to_string(),
        ));
    }

    // Verify the user exists
    let exists = sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1)")
        .bind(contact_id)
        .fetch_one(&state.pg_pool)
        .await
        .map_err(|e| AppError::Database(format!("failed to check user: {}", e)))?;

    if !exists {
        return Err(AppError::NotFound("user not found".to_string()));
    }

    sqlx::query(
        "INSERT INTO contacts (user_id, contact_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(user_id.0)
    .bind(contact_id)
    .execute(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to add contact: {}", e)))?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

/// DELETE /api/v1/contacts/:contact_id — remove a contact
async fn remove_contact(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(contact_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let contact_uuid: uuid::Uuid = contact_id
        .parse()
        .map_err(|_| AppError::Validation("invalid contact_id".to_string()))?;

    sqlx::query("DELETE FROM contacts WHERE user_id = $1 AND contact_id = $2")
        .bind(user_id.0)
        .bind(contact_uuid)
        .execute(&state.pg_pool)
        .await
        .map_err(|e| AppError::Database(format!("failed to remove contact: {}", e)))?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct UpdateContactRequest {
    pub display_name: Option<String>,
}

/// PUT /api/v1/contacts/:contact_id — update a contact (custom display name)
async fn update_contact(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(contact_id): Path<String>,
    Json(req): Json<UpdateContactRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let contact_uuid: uuid::Uuid = contact_id
        .parse()
        .map_err(|_| AppError::Validation("invalid contact_id".to_string()))?;

    sqlx::query("UPDATE contacts SET display_name = $3 WHERE user_id = $1 AND contact_id = $2")
        .bind(user_id.0)
        .bind(contact_uuid)
        .bind(req.display_name)
        .execute(&state.pg_pool)
        .await
        .map_err(|e| AppError::Database(format!("failed to update contact: {}", e)))?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct BlockRequest {
    pub blocked: bool,
}

/// PUT /api/v1/contacts/:contact_id/block — block or unblock a user
async fn block_contact(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(contact_id): Path<String>,
    Json(req): Json<BlockRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let contact_uuid: uuid::Uuid = contact_id
        .parse()
        .map_err(|_| AppError::Validation("invalid contact_id".to_string()))?;

    if contact_uuid == user_id.0 {
        return Err(AppError::Validation("cannot block yourself".to_string()));
    }

    let blocked_at = if req.blocked {
        Some(chrono::Utc::now())
    } else {
        None
    };

    // Upsert into contacts — ensure the contact row exists for blocking
    sqlx::query(
        "INSERT INTO contacts (user_id, contact_id, is_blocked, blocked_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (user_id, contact_id) DO UPDATE SET is_blocked = $3, blocked_at = $4",
    )
    .bind(user_id.0)
    .bind(contact_uuid)
    .bind(req.blocked)
    .bind(blocked_at)
    .execute(&state.pg_pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to update block status: {}", e)))?;

    // Update Redis blocked_by set for fast message-router lookups
    let blocked_key = messenger_common::redis_keys::blocked_by(&UserId(user_id.0));
    let mut redis = state.redis.clone();
    if req.blocked {
        let _: () = redis::cmd("SADD")
            .arg(&blocked_key)
            .arg(contact_uuid.to_string())
            .query_async(&mut redis)
            .await
            .map_err(|e| AppError::Database(format!("redis SADD failed: {}", e)))?;
    } else {
        let _: () = redis::cmd("SREM")
            .arg(&blocked_key)
            .arg(contact_uuid.to_string())
            .query_async(&mut redis)
            .await
            .map_err(|e| AppError::Database(format!("redis SREM failed: {}", e)))?;
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}
