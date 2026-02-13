//! Conversation routes — ScyllaDB backed

use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
    http::Extensions,
    routing::get,
    Json, Router,
};
use messenger_common::{AppError, ConversationId, UserId};
use scylla::frame::value::CqlTimestamp;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Serialize)]
pub struct ParticipantInfo {
    pub user_id: String,
    pub display_name: Option<String>,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub phone_masked: Option<String>,
    pub email_masked: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConversationSummary {
    pub conversation_id: String,
    pub conversation_type: i8,
    pub last_message_at: Option<i64>,
    pub participants: Vec<ParticipantInfo>,
}

#[derive(Debug, Deserialize)]
pub struct CreateConversationRequest {
    pub recipient_id: String,
}

#[derive(Debug, Serialize)]
pub struct ConversationCreated {
    pub conversation_id: String,
    pub conversation_type: i8,
}

#[derive(Debug, Serialize)]
pub struct MessageResponse {
    pub message_id: String,
    pub sender_id: String,
    pub sequence_num: i64,
    pub content_type: i8,
    pub server_timestamp: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct MessagesQuery {
    pub before_seq: Option<i64>,
    pub limit: Option<i32>,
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

/// GET /api/v1/conversations — list user's conversations
async fn list_conversations(
    State(state): State<AppState>,
    extensions: Extensions,
) -> Result<Json<Vec<ConversationSummary>>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    // Query user_conversations for this user (ordered by last_message_at DESC)
    let query = "SELECT conversation_id, last_message_at FROM user_conversations WHERE user_id = ? LIMIT 50";
    let result = state
        .scylla
        .query_unpaged(query, (user_id.0,))
        .await
        .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

    // First pass: collect conversation IDs and types
    struct ConvInfo {
        conversation_id: uuid::Uuid,
        conversation_type: i8,
        last_message_at: Option<i64>,
    }

    let mut conv_infos = Vec::new();

    if let Some(rows) = result.rows {
        for row in rows {
            let (conv_id, last_msg_at): (uuid::Uuid, Option<CqlTimestamp>) = row
                .into_typed()
                .map_err(|e| AppError::Database(format!("row deserialization failed: {}", e)))?;

            // Look up conversation type from conversations table
            let conv_query = "SELECT type FROM conversations WHERE conversation_id = ?";
            let conv_result = state
                .scylla
                .query_unpaged(conv_query, (conv_id,))
                .await
                .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

            let conv_type: i8 = if let Some(conv_rows) = conv_result.rows {
                if let Some(conv_row) = conv_rows.into_iter().next() {
                    let (t,): (i8,) = conv_row.into_typed().map_err(|e| {
                        AppError::Database(format!("row deserialization failed: {}", e))
                    })?;
                    t
                } else {
                    0 // default to direct
                }
            } else {
                0
            };

            conv_infos.push(ConvInfo {
                conversation_id: conv_id,
                conversation_type: conv_type,
                last_message_at: last_msg_at.map(|t| t.0),
            });
        }
    }

    // Second pass: for each conversation, get member user_ids from ScyllaDB
    let mut conv_members: HashMap<uuid::Uuid, Vec<uuid::Uuid>> = HashMap::new();
    let mut all_member_ids: HashSet<uuid::Uuid> = HashSet::new();

    for info in &conv_infos {
        let members_query = "SELECT user_id FROM conversation_members WHERE conversation_id = ?";
        let members_result = state
            .scylla
            .query_unpaged(members_query, (info.conversation_id,))
            .await
            .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

        let mut member_ids = Vec::new();
        if let Some(rows) = members_result.rows {
            for row in rows {
                let (member_id,): (uuid::Uuid,) = row.into_typed().map_err(|e| {
                    AppError::Database(format!("row deserialization failed: {}", e))
                })?;
                // Exclude the requesting user from participants
                if member_id != user_id.0 {
                    member_ids.push(member_id);
                    all_member_ids.insert(member_id);
                }
            }
        }
        conv_members.insert(info.conversation_id, member_ids);
    }

    // Batch-fetch user profiles from PostgreSQL
    let member_ids_vec: Vec<uuid::Uuid> = all_member_ids.into_iter().collect();
    let mut profiles: HashMap<uuid::Uuid, ParticipantInfo> = HashMap::new();

    if !member_ids_vec.is_empty() {
        let rows = sqlx::query(
            "SELECT id, display_name, nickname, avatar_url, phone_masked, email_masked
             FROM users WHERE id = ANY($1)",
        )
        .bind(&member_ids_vec)
        .fetch_all(&state.pg_pool)
        .await
        .map_err(|e| AppError::Database(format!("failed to fetch user profiles: {}", e)))?;

        for row in rows {
            let id: uuid::Uuid = row.get("id");
            profiles.insert(
                id,
                ParticipantInfo {
                    user_id: id.to_string(),
                    display_name: row.get("display_name"),
                    nickname: row.get("nickname"),
                    avatar_url: row.get("avatar_url"),
                    phone_masked: row.get("phone_masked"),
                    email_masked: row.get("email_masked"),
                },
            );
        }
    }

    // Build final summaries with participants
    let summaries = conv_infos
        .into_iter()
        .map(|info| {
            let participants = conv_members
                .get(&info.conversation_id)
                .map(|ids| {
                    ids.iter()
                        .filter_map(|id| {
                            profiles.get(id).map(|p| ParticipantInfo {
                                user_id: p.user_id.clone(),
                                display_name: p.display_name.clone(),
                                nickname: p.nickname.clone(),
                                avatar_url: p.avatar_url.clone(),
                                phone_masked: p.phone_masked.clone(),
                                email_masked: p.email_masked.clone(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            ConversationSummary {
                conversation_id: info.conversation_id.to_string(),
                conversation_type: info.conversation_type,
                last_message_at: info.last_message_at,
                participants,
            }
        })
        .collect();

    Ok(Json(summaries))
}

/// POST /api/v1/conversations — create a 1:1 conversation
async fn create_conversation(
    State(state): State<AppState>,
    extensions: Extensions,
    Json(req): Json<CreateConversationRequest>,
) -> Result<Json<ConversationCreated>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let recipient_id: UserId = req
        .recipient_id
        .parse()
        .map_err(|_| AppError::Validation("invalid recipient_id".to_string()))?;

    if user_id.0 == recipient_id.0 {
        return Err(AppError::Validation(
            "cannot create conversation with yourself".to_string(),
        ));
    }

    let conversation_id = ConversationId::new();
    let now = CqlTimestamp(chrono::Utc::now().timestamp_millis());
    let conv_type: i8 = 0; // direct
    let member_role: i8 = 0; // member

    // Insert conversation
    let conv_query = "INSERT INTO conversations (conversation_id, type, created_at, last_message_at, last_sequence) VALUES (?, ?, ?, ?, 0)";
    state
        .scylla
        .query_unpaged(conv_query, (conversation_id.0, conv_type, now, now))
        .await
        .map_err(|e| AppError::Database(format!("failed to create conversation: {}", e)))?;

    // Insert conversation_members for both users
    let member_query = "INSERT INTO conversation_members (conversation_id, user_id, role, joined_at, last_read_seq) VALUES (?, ?, ?, ?, 0)";
    state
        .scylla
        .query_unpaged(
            member_query,
            (conversation_id.0, user_id.0, member_role, now),
        )
        .await
        .map_err(|e| AppError::Database(format!("failed to add member: {}", e)))?;
    state
        .scylla
        .query_unpaged(
            member_query,
            (conversation_id.0, recipient_id.0, member_role, now),
        )
        .await
        .map_err(|e| AppError::Database(format!("failed to add member: {}", e)))?;

    // Insert user_conversations for both users
    let user_conv_query = "INSERT INTO user_conversations (user_id, last_message_at, conversation_id) VALUES (?, ?, ?)";
    state
        .scylla
        .query_unpaged(user_conv_query, (user_id.0, now, conversation_id.0))
        .await
        .map_err(|e| AppError::Database(format!("failed to add user_conversation: {}", e)))?;
    state
        .scylla
        .query_unpaged(user_conv_query, (recipient_id.0, now, conversation_id.0))
        .await
        .map_err(|e| AppError::Database(format!("failed to add user_conversation: {}", e)))?;

    Ok(Json(ConversationCreated {
        conversation_id: conversation_id.to_string(),
        conversation_type: conv_type,
    }))
}

/// GET /api/v1/conversations/:id/messages — message history
async fn get_messages(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
    Query(query): Query<MessagesQuery>,
) -> Result<Json<Vec<MessageResponse>>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let conversation_id: ConversationId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid conversation_id".to_string()))?;

    // Verify the user is a member of this conversation
    let membership_query =
        "SELECT user_id FROM conversation_members WHERE conversation_id = ? AND user_id = ?";
    let membership_result = state
        .scylla
        .query_unpaged(membership_query, (conversation_id.0, user_id.0))
        .await
        .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

    if membership_result.rows.is_none_or(|rows| rows.is_empty()) {
        return Err(AppError::Forbidden(
            "not a member of this conversation".to_string(),
        ));
    }

    let before_seq = query.before_seq.unwrap_or(i64::MAX);
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    // Query messages_by_conversation (DESC clustering order)
    let msg_query = "SELECT message_id, sender_id, sequence_num, content_type, server_timestamp FROM messages_by_conversation WHERE conversation_id = ? AND sequence_num < ? LIMIT ?";
    let result = state
        .scylla
        .query_unpaged(msg_query, (conversation_id.0, before_seq, limit))
        .await
        .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

    let mut messages = Vec::new();

    if let Some(rows) = result.rows {
        for row in rows {
            let (msg_id, sender_id, seq_num, content_type, server_ts): (
                uuid::Uuid,
                uuid::Uuid,
                i64,
                i8,
                Option<CqlTimestamp>,
            ) = row
                .into_typed()
                .map_err(|e| AppError::Database(format!("row deserialization failed: {}", e)))?;

            messages.push(MessageResponse {
                message_id: msg_id.to_string(),
                sender_id: sender_id.to_string(),
                sequence_num: seq_num,
                content_type,
                server_timestamp: server_ts.map(|t| t.0),
            });
        }
    }

    Ok(Json(messages))
}
