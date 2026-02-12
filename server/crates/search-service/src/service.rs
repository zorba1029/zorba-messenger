//! Search service — server-side full-text search over encrypted messages

use std::sync::Arc;

use anyhow::{anyhow, Result};
use messenger_common::gen::{envelope, Envelope};
use messenger_common::{crypto, ConversationId, UserId};
use scylla::frame::value::CqlTimestamp;
use scylla::Session;
use tracing::{debug, warn};

use crate::models::{SearchHit, SearchResult};

/// Row type returned from the messages_by_conversation query
type MessageRow = (
    uuid::Uuid,              // message_id
    uuid::Uuid,              // sender_id
    i64,                     // sequence_num
    Option<Vec<u8>>,         // encrypted_content
    Option<CqlTimestamp>,    // server_timestamp
    Option<bool>,            // is_deleted
    Option<Vec<uuid::Uuid>>, // deleted_for
);

/// Maximum number of messages to scan internally for matching
const MAX_SCAN_LIMIT: i32 = 1000;

/// Default number of results to return
const DEFAULT_RESULT_LIMIT: i32 = 50;

/// Maximum number of results to return
const MAX_RESULT_LIMIT: i32 = 200;

/// Maximum length of a content preview snippet
const MAX_PREVIEW_LEN: usize = 200;

/// Server-side search service that queries ScyllaDB, decrypts, and text-matches
pub struct SearchService {
    session: Arc<Session>,
    encryption_key: [u8; 32],
}

impl SearchService {
    /// Create a new SearchService
    pub fn new(session: Arc<Session>, encryption_key: [u8; 32]) -> Self {
        Self {
            session,
            encryption_key,
        }
    }

    /// Search messages in a conversation by text query.
    ///
    /// 1. Validates user membership in the conversation
    /// 2. Scans messages (up to 1000) in descending sequence order
    /// 3. Decrypts each message, performs case-insensitive text match
    /// 4. Returns matching hits with content previews
    pub async fn search(
        &self,
        conversation_id: &ConversationId,
        user_id: &UserId,
        query: &str,
        before_seq: Option<i64>,
        limit: Option<i32>,
    ) -> Result<SearchResult> {
        // Validate query is non-empty
        let query = query.trim();
        if query.is_empty() {
            return Err(anyhow!("search query cannot be empty"));
        }

        // Validate user is a member of this conversation
        if !self.validate_membership(conversation_id, user_id).await? {
            return Err(anyhow!("user is not a member of this conversation"));
        }

        let result_limit = limit
            .unwrap_or(DEFAULT_RESULT_LIMIT)
            .clamp(1, MAX_RESULT_LIMIT);
        let before = before_seq.unwrap_or(i64::MAX);
        let query_lower = query.to_lowercase();

        // Query messages from ScyllaDB in descending sequence order
        // We scan up to MAX_SCAN_LIMIT messages internally to find enough matches
        let cql = r#"
            SELECT message_id, sender_id, sequence_num, encrypted_content,
                   server_timestamp, is_deleted, deleted_for
            FROM messages_by_conversation
            WHERE conversation_id = ? AND sequence_num < ?
            LIMIT ?
        "#;

        let result = self
            .session
            .query_unpaged(cql, (conversation_id.0, before, MAX_SCAN_LIMIT))
            .await?;

        let mut hits = Vec::new();
        let mut total_scanned: usize = 0;

        if let Some(rows) = result.rows {
            for row in rows {
                total_scanned += 1;

                // Deserialize row columns
                let (
                    message_id,
                    sender_id,
                    sequence_num,
                    encrypted_content,
                    server_timestamp,
                    is_deleted,
                    deleted_for,
                ): MessageRow = row.into_typed()?;

                // Skip deleted messages
                if is_deleted.unwrap_or(false) {
                    continue;
                }

                // Skip messages deleted for this user
                if let Some(ref deleted_users) = deleted_for {
                    if deleted_users.contains(&user_id.0) {
                        continue;
                    }
                }

                // Skip messages with no content
                let encrypted = match encrypted_content {
                    Some(data) if !data.is_empty() => data,
                    _ => continue,
                };

                // Decrypt the message content
                let decrypted = match crypto::decrypt(&encrypted, &self.encryption_key) {
                    Ok(data) => data,
                    Err(e) => {
                        warn!(
                            message_id = %message_id,
                            "Failed to decrypt message during search: {}",
                            e
                        );
                        continue;
                    }
                };

                // Decode the protobuf Envelope
                let envelope = match <Envelope as prost::Message>::decode(decrypted.as_slice()) {
                    Ok(env) => env,
                    Err(e) => {
                        warn!(
                            message_id = %message_id,
                            "Failed to decode envelope during search: {}",
                            e
                        );
                        continue;
                    }
                };

                // Extract text from the message payload
                let text = match envelope.payload {
                    Some(envelope::Payload::Message(ref msg_content)) => &msg_content.text,
                    _ => continue,
                };

                if text.is_empty() {
                    continue;
                }

                // Case-insensitive text match
                let text_lower = text.to_lowercase();
                if let Some(match_pos) = text_lower.find(&query_lower) {
                    let preview = build_preview(text, match_pos, query.len());
                    let ts = server_timestamp.map(|t| t.0);

                    hits.push(SearchHit {
                        message_id: message_id.to_string(),
                        sender_id: sender_id.to_string(),
                        sequence_num,
                        content_preview: preview,
                        server_timestamp: ts,
                    });

                    if hits.len() >= result_limit as usize {
                        break;
                    }
                }
            }
        }

        debug!(
            conversation_id = %conversation_id,
            query = query,
            scanned = total_scanned,
            matches = hits.len(),
            "Search completed"
        );

        Ok(SearchResult {
            hits,
            total_scanned,
            conversation_id: conversation_id.to_string(),
        })
    }

    /// Check if a user is a member of a conversation
    async fn validate_membership(
        &self,
        conversation_id: &ConversationId,
        user_id: &UserId,
    ) -> Result<bool> {
        let cql =
            "SELECT user_id FROM conversation_members WHERE conversation_id = ? AND user_id = ?";
        let result = self
            .session
            .query_unpaged(cql, (conversation_id.0, user_id.0))
            .await?;
        Ok(result.rows.is_some_and(|rows| !rows.is_empty()))
    }
}

/// Build a content preview snippet around the match position.
/// Returns up to MAX_PREVIEW_LEN chars centered on the match.
fn build_preview(text: &str, match_byte_pos: usize, query_len: usize) -> String {
    // The match_byte_pos comes from lowercase comparison, but we want to show
    // original text. Since to_lowercase can change byte lengths for some chars,
    // we do a simple approach: find the match in original text case-insensitively.
    let text_lower = text.to_lowercase();
    let query_lower = &text_lower[match_byte_pos..match_byte_pos + query_len];

    // Find the corresponding position in original text by scanning char boundaries
    // For ASCII-heavy content this is identity; for Unicode we re-search
    let original_match_pos = text
        .to_lowercase()
        .find(query_lower)
        .unwrap_or(match_byte_pos);

    if text.len() <= MAX_PREVIEW_LEN {
        return text.to_string();
    }

    // Center the preview around the match
    let half = MAX_PREVIEW_LEN / 2;
    let start = if original_match_pos > half {
        // Find a valid char boundary
        let target = original_match_pos - half;
        text.ceil_char_boundary(target)
    } else {
        0
    };

    let end = {
        let target = start + MAX_PREVIEW_LEN;
        if target >= text.len() {
            text.len()
        } else {
            text.floor_char_boundary(target)
        }
    };

    let mut preview = String::new();
    if start > 0 {
        preview.push_str("...");
    }
    preview.push_str(&text[start..end]);
    if end < text.len() {
        preview.push_str("...");
    }
    preview
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_preview_short_text() {
        let text = "Hello world";
        let preview = build_preview(text, 6, 5);
        assert_eq!(preview, "Hello world");
    }

    #[test]
    fn test_build_preview_long_text_match_at_start() {
        let text = "a".repeat(300);
        let preview = build_preview(&text, 0, 1);
        assert!(preview.len() <= MAX_PREVIEW_LEN + 6); // +6 for "..." on each side
        assert!(!preview.starts_with("..."));
        assert!(preview.ends_with("..."));
    }

    #[test]
    fn test_build_preview_long_text_match_in_middle() {
        let mut text = "x".repeat(150);
        text.push_str("MATCH");
        text.push_str(&"y".repeat(150));
        let lower = text.to_lowercase();
        let pos = lower.find("match").unwrap_or(0);
        let preview = build_preview(&text, pos, 5);
        assert!(preview.starts_with("..."));
        assert!(preview.ends_with("..."));
        assert!(preview.contains("MATCH"));
    }

    #[test]
    fn test_build_preview_match_at_end() {
        let mut text = "z".repeat(250);
        text.push_str("findme");
        let lower = text.to_lowercase();
        let pos = lower.find("findme").unwrap_or(0);
        let preview = build_preview(&text, pos, 6);
        assert!(preview.starts_with("..."));
        assert!(preview.contains("findme"));
    }
}
