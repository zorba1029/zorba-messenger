//! Conversation settings routes — pin, mute, archive

use crate::state::AppState;
use axum::{
    extract::{Path, State},
    http::Extensions,
    routing::put,
    Json, Router,
};
use messenger_common::{AppError, ConversationId, UserId};
use scylla::frame::value::CqlTimestamp;
use serde::Deserialize;

const MAX_PINNED: usize = 5;

/// Conversation settings routes
pub fn conversation_settings_routes() -> Router<AppState> {
    Router::new()
        .route("/conversations/{id}/pin", put(pin_conversation))
        .route("/conversations/{id}/mute", put(mute_conversation))
        .route("/conversations/{id}/archive", put(archive_conversation))
}

// --- Pin ---

#[derive(Debug, Deserialize)]
pub struct PinRequest {
    pub pinned: bool,
}

/// PUT /api/v1/conversations/:id/pin — pin or unpin a conversation
async fn pin_conversation(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
    Json(req): Json<PinRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let conversation_id: ConversationId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid conversation_id".to_string()))?;

    // Verify membership
    verify_membership(&state, &conversation_id, user_id).await?;

    if req.pinned {
        // Check pin limit by counting pinned conversations
        let pinned_query =
            "SELECT conversation_id, is_pinned FROM user_conversation_settings WHERE user_id = ?";
        let pinned_result = state
            .scylla
            .query_unpaged(pinned_query, (user_id.0,))
            .await
            .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

        let mut current_pinned_count: usize = 0;
        let mut already_pinned = false;

        if let Some(rows) = pinned_result.rows {
            for row in rows {
                let (cid, is_pinned): (uuid::Uuid, Option<bool>) =
                    row.into_typed().map_err(|e| {
                        AppError::Database(format!("row deserialization failed: {}", e))
                    })?;
                if is_pinned.unwrap_or(false) {
                    current_pinned_count += 1;
                    if cid == conversation_id.0 {
                        already_pinned = true;
                    }
                }
            }
        }

        if current_pinned_count >= MAX_PINNED && !already_pinned {
            return Err(AppError::Validation(format!(
                "maximum {} pinned conversations reached",
                MAX_PINNED
            )));
        }

        let now = CqlTimestamp(chrono::Utc::now().timestamp_millis());
        let upsert = "INSERT INTO user_conversation_settings (user_id, conversation_id, is_pinned, pinned_at) VALUES (?, ?, true, ?)";
        state
            .scylla
            .query_unpaged(upsert, (user_id.0, conversation_id.0, now))
            .await
            .map_err(|e| AppError::Database(format!("failed to pin: {}", e)))?;
    } else {
        let update = "UPDATE user_conversation_settings SET is_pinned = false, pinned_at = null WHERE user_id = ? AND conversation_id = ?";
        state
            .scylla
            .query_unpaged(update, (user_id.0, conversation_id.0))
            .await
            .map_err(|e| AppError::Database(format!("failed to unpin: {}", e)))?;
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}

// --- Mute ---

#[derive(Debug, Deserialize)]
pub struct MuteRequest {
    pub muted_until: i64, // unix ms, 0 to unmute
}

/// PUT /api/v1/conversations/:id/mute — mute or unmute a conversation
async fn mute_conversation(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
    Json(req): Json<MuteRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let conversation_id: ConversationId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid conversation_id".to_string()))?;

    // Verify membership
    verify_membership(&state, &conversation_id, user_id).await?;

    if req.muted_until > 0 {
        let muted_ts = CqlTimestamp(req.muted_until);
        let update = "UPDATE conversation_members SET muted_until = ? WHERE conversation_id = ? AND user_id = ?";
        state
            .scylla
            .query_unpaged(update, (muted_ts, conversation_id.0, user_id.0))
            .await
            .map_err(|e| AppError::Database(format!("failed to mute: {}", e)))?;
    } else {
        // Unmute — set to null
        let update = "UPDATE conversation_members SET muted_until = null WHERE conversation_id = ? AND user_id = ?";
        state
            .scylla
            .query_unpaged(update, (conversation_id.0, user_id.0))
            .await
            .map_err(|e| AppError::Database(format!("failed to unmute: {}", e)))?;
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}

// --- Archive ---

#[derive(Debug, Deserialize)]
pub struct ArchiveRequest {
    pub archived: bool,
}

/// PUT /api/v1/conversations/:id/archive — archive or unarchive a conversation
async fn archive_conversation(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
    Json(req): Json<ArchiveRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let conversation_id: ConversationId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid conversation_id".to_string()))?;

    // Verify membership
    verify_membership(&state, &conversation_id, user_id).await?;

    if req.archived {
        let now = CqlTimestamp(chrono::Utc::now().timestamp_millis());
        let upsert = "INSERT INTO user_conversation_settings (user_id, conversation_id, is_archived, archived_at) VALUES (?, ?, true, ?)";
        state
            .scylla
            .query_unpaged(upsert, (user_id.0, conversation_id.0, now))
            .await
            .map_err(|e| AppError::Database(format!("failed to archive: {}", e)))?;
    } else {
        let update = "UPDATE user_conversation_settings SET is_archived = false, archived_at = null WHERE user_id = ? AND conversation_id = ?";
        state
            .scylla
            .query_unpaged(update, (user_id.0, conversation_id.0))
            .await
            .map_err(|e| AppError::Database(format!("failed to unarchive: {}", e)))?;
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}

// --- Helpers ---

async fn verify_membership(
    state: &AppState,
    conversation_id: &ConversationId,
    user_id: &UserId,
) -> Result<(), AppError> {
    let query =
        "SELECT user_id FROM conversation_members WHERE conversation_id = ? AND user_id = ?";
    let result = state
        .scylla
        .query_unpaged(query, (conversation_id.0, user_id.0))
        .await
        .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

    if result.rows.is_none_or(|rows| rows.is_empty()) {
        return Err(AppError::Forbidden(
            "not a member of this conversation".to_string(),
        ));
    }
    Ok(())
}
