//! Search request/response models

use serde::{Deserialize, Serialize};

/// Search request parameters
#[derive(Debug, Deserialize)]
pub struct SearchRequest {
    pub conversation_id: String,
    pub query: String,
    pub before_seq: Option<i64>,
    pub limit: Option<i32>,
}

/// A single search hit with message metadata and content preview
#[derive(Debug, Serialize)]
pub struct SearchHit {
    pub message_id: String,
    pub sender_id: String,
    pub sequence_num: i64,
    pub content_preview: String,
    pub server_timestamp: Option<i64>,
}

/// Search result containing matching messages
#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub total_scanned: usize,
    pub conversation_id: String,
}
