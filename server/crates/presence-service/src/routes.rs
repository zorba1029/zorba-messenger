//! HTTP route handlers for the presence server

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use messenger_common::{ConversationId, UserId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::PresenceService;

/// Shared state for route handlers
pub type AppState = Arc<PresenceService>;

// --- Request/Response types ---

#[derive(Debug, Deserialize)]
pub struct OnlineRequest {
    pub user_id: String,
    pub server_id: String,
    pub device_id: String,
}

#[derive(Debug, Deserialize)]
pub struct OfflineRequest {
    pub user_id: String,
}

#[derive(Debug, Deserialize)]
pub struct HeartbeatRequest {
    pub user_id: String,
}

#[derive(Debug, Deserialize)]
pub struct BatchRequest {
    pub user_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct TypingRequest {
    pub conversation_id: String,
    pub user_id: String,
}

#[derive(Debug, Serialize)]
pub struct PresenceResponse {
    pub user_id: String,
    pub status: String,
    pub server_id: Option<String>,
    pub last_seen: i64,
    pub device_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BatchEntry {
    pub user_id: String,
    pub status: String,
    pub server_id: Option<String>,
    pub last_seen: i64,
    pub device_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

// --- Helper ---

fn parse_uuid(s: &str) -> Result<Uuid, (StatusCode, Json<ErrorResponse>)> {
    s.parse::<Uuid>().map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: format!("invalid UUID: {}", s),
            }),
        )
    })
}

// --- Routes ---

pub fn presence_routes() -> Router<AppState> {
    Router::new()
        .route("/presence/online", post(handle_online))
        .route("/presence/offline", post(handle_offline))
        .route("/presence/heartbeat", post(handle_heartbeat))
        .route("/presence/{user_id}", get(handle_get_presence))
        .route("/presence/batch", post(handle_batch))
        .route("/typing/start", post(handle_typing_start))
        .route("/typing/stop", post(handle_typing_stop))
        .route("/health", get(handle_health))
}

async fn handle_online(
    State(service): State<AppState>,
    Json(req): Json<OnlineRequest>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let user_id = UserId(parse_uuid(&req.user_id)?);

    service
        .set_online(user_id, &req.server_id, &req.device_id)
        .await
        .map_err(|e| {
            tracing::error!("set_online failed: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "internal error".to_string(),
                }),
            )
        })?;

    Ok(StatusCode::OK)
}

async fn handle_offline(
    State(service): State<AppState>,
    Json(req): Json<OfflineRequest>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let user_id = UserId(parse_uuid(&req.user_id)?);

    service.set_offline(user_id).await.map_err(|e| {
        tracing::error!("set_offline failed: {e}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "internal error".to_string(),
            }),
        )
    })?;

    Ok(StatusCode::OK)
}

async fn handle_heartbeat(
    State(service): State<AppState>,
    Json(req): Json<HeartbeatRequest>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let user_id = UserId(parse_uuid(&req.user_id)?);

    service.refresh_presence(user_id).await.map_err(|e| {
        tracing::error!("refresh_presence failed: {e}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "internal error".to_string(),
            }),
        )
    })?;

    Ok(StatusCode::OK)
}

async fn handle_get_presence(
    State(service): State<AppState>,
    Path(user_id_str): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorResponse>)> {
    let user_id = UserId(parse_uuid(&user_id_str)?);

    let presence = service.get_presence(user_id).await.map_err(|e| {
        tracing::error!("get_presence failed: {e}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "internal error".to_string(),
            }),
        )
    })?;

    match presence {
        Some(status) => Ok(Json(PresenceResponse {
            user_id: user_id_str,
            status: status.status,
            server_id: status.server_id,
            last_seen: status.last_seen,
            device_id: status.device_id,
        })),
        None => Ok(Json(PresenceResponse {
            user_id: user_id_str,
            status: "offline".to_string(),
            server_id: None,
            last_seen: 0,
            device_id: None,
        })),
    }
}

async fn handle_batch(
    State(service): State<AppState>,
    Json(req): Json<BatchRequest>,
) -> Result<Json<Vec<BatchEntry>>, (StatusCode, Json<ErrorResponse>)> {
    let mut user_ids = Vec::with_capacity(req.user_ids.len());
    for uid_str in &req.user_ids {
        user_ids.push(UserId(parse_uuid(uid_str)?));
    }

    let results = service.get_presence_batch(&user_ids).await.map_err(|e| {
        tracing::error!("get_presence_batch failed: {e}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "internal error".to_string(),
            }),
        )
    })?;

    let entries: Vec<BatchEntry> = results
        .into_iter()
        .map(|(uid, presence)| {
            let (status, server_id, last_seen, device_id) = match presence {
                Some(p) => (p.status, p.server_id, p.last_seen, p.device_id),
                None => ("offline".to_string(), None, 0, None),
            };
            BatchEntry {
                user_id: uid.to_string(),
                status,
                server_id,
                last_seen,
                device_id,
            }
        })
        .collect();

    Ok(Json(entries))
}

async fn handle_typing_start(
    State(service): State<AppState>,
    Json(req): Json<TypingRequest>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let conversation_id = ConversationId(parse_uuid(&req.conversation_id)?);
    let user_id = UserId(parse_uuid(&req.user_id)?);

    service
        .start_typing(conversation_id, user_id)
        .await
        .map_err(|e| {
            tracing::error!("start_typing failed: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "internal error".to_string(),
                }),
            )
        })?;

    Ok(StatusCode::OK)
}

async fn handle_typing_stop(
    State(service): State<AppState>,
    Json(req): Json<TypingRequest>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let conversation_id = ConversationId(parse_uuid(&req.conversation_id)?);
    let user_id = UserId(parse_uuid(&req.user_id)?);

    service
        .stop_typing(conversation_id, user_id)
        .await
        .map_err(|e| {
            tracing::error!("stop_typing failed: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "internal error".to_string(),
                }),
            )
        })?;

    Ok(StatusCode::OK)
}

async fn handle_health() -> StatusCode {
    StatusCode::OK
}
