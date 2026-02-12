//! Conversation routes (stubs for Phase 1)

use crate::state::AppState;
use axum::{extract::Path, routing::get, Json, Router};
use messenger_common::AppError;
use serde::Serialize;

#[derive(Debug, Serialize)]
struct StubResponse {
    message: String,
}

/// Conversation routes
pub fn conversation_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/conversations",
            get(list_conversations).post(create_conversation),
        )
        .route("/conversations/{id}/messages", get(get_messages))
}

/// GET /api/v1/conversations
async fn list_conversations() -> Result<Json<StubResponse>, AppError> {
    Err(AppError::Internal(anyhow::anyhow!(
        "conversations endpoint not yet implemented — requires ScyllaDB integration (Phase 2)"
    )))
}

/// POST /api/v1/conversations
async fn create_conversation() -> Result<Json<StubResponse>, AppError> {
    Err(AppError::Internal(anyhow::anyhow!(
        "create conversation not yet implemented — requires ScyllaDB integration (Phase 2)"
    )))
}

/// GET /api/v1/conversations/:id/messages
async fn get_messages(Path(_id): Path<String>) -> Result<Json<StubResponse>, AppError> {
    Err(AppError::Internal(anyhow::anyhow!(
        "message history not yet implemented — requires ScyllaDB integration (Phase 2)"
    )))
}
