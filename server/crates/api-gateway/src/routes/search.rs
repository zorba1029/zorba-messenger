//! Search routes — full-text message search via ScyllaDB

use crate::state::AppState;
use axum::{
    extract::{Query, State},
    http::Extensions,
    routing::get,
    Json, Router,
};
use messenger_common::{AppError, ConversationId, UserId};
use messenger_search_service::SearchResult;
use serde::Deserialize;

/// Search routes
pub fn search_routes() -> Router<AppState> {
    Router::new().route("/search", get(search_messages))
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: String,
    conversation_id: String,
    before_seq: Option<i64>,
    limit: Option<i32>,
}

/// GET /search?q=...&conversation_id=...&before_seq=...&limit=...
async fn search_messages(
    State(state): State<AppState>,
    extensions: Extensions,
    Query(query): Query<SearchQuery>,
) -> Result<Json<SearchResult>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    if query.q.is_empty() {
        return Err(AppError::Validation(
            "query 'q' cannot be empty".to_string(),
        ));
    }

    let conversation_id: ConversationId = query
        .conversation_id
        .parse()
        .map_err(|_| AppError::Validation("invalid conversation_id".to_string()))?;

    let result = state
        .search_service
        .search(
            &conversation_id,
            user_id,
            &query.q,
            query.before_seq,
            query.limit,
        )
        .await
        .map_err(|e| AppError::Database(format!("search failed: {}", e)))?;

    Ok(Json(result))
}
