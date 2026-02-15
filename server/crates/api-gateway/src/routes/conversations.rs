//! Conversation routes — ScyllaDB backed

use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
    http::Extensions,
    routing::get,
    Json, Router,
};
use messenger_common::gen::{envelope, Envelope, GroupEventPayload};
use messenger_common::{crypto, redis_keys, AppError, ConversationId, UserId};
use prost::Message;
use rdkafka::producer::FutureRecord;
use redis::AsyncCommands;
use scylla::frame::value::CqlTimestamp;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tracing::{debug, warn};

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
    // Server-side conversation state
    pub last_sequence: i64,
    pub last_read_seq: i64,
    pub muted_until: Option<i64>,
    pub unread_count: i64,
    pub is_pinned: bool,
    pub pinned_at: Option<i64>,
    pub is_archived: bool,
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
    pub text: Option<String>,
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
        .route(
            "/conversations/{id}",
            axum::routing::delete(delete_conversation),
        )
        .route("/conversations/{id}/messages", get(get_messages))
        .route("/conversations/{id}/read", axum::routing::post(mark_read))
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

    // First pass: collect conversation IDs and types + last_sequence
    struct ConvInfo {
        conversation_id: uuid::Uuid,
        conversation_type: i8,
        last_message_at: Option<i64>,
        last_sequence: i64,
    }

    let mut conv_infos = Vec::new();

    if let Some(rows) = result.rows {
        for row in rows {
            let (conv_id, last_msg_at): (uuid::Uuid, Option<CqlTimestamp>) = row
                .into_typed()
                .map_err(|e| AppError::Database(format!("row deserialization failed: {}", e)))?;

            // Look up conversation type + last_sequence from conversations table
            let conv_query =
                "SELECT type, last_sequence FROM conversations WHERE conversation_id = ?";
            let conv_result = state
                .scylla
                .query_unpaged(conv_query, (conv_id,))
                .await
                .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

            let (conv_type, last_sequence): (i8, i64) = if let Some(conv_rows) = conv_result.rows {
                if let Some(conv_row) = conv_rows.into_iter().next() {
                    let (t, seq): (i8, Option<i64>) = conv_row.into_typed().map_err(|e| {
                        AppError::Database(format!("row deserialization failed: {}", e))
                    })?;
                    (t, seq.unwrap_or(0))
                } else {
                    (0, 0)
                }
            } else {
                (0, 0)
            };

            conv_infos.push(ConvInfo {
                conversation_id: conv_id,
                conversation_type: conv_type,
                last_message_at: last_msg_at.map(|t| t.0),
                last_sequence,
            });
        }
    }

    // Second pass: for each conversation, get member user_ids + requesting user's read state
    let mut conv_members: HashMap<uuid::Uuid, Vec<uuid::Uuid>> = HashMap::new();
    let mut all_member_ids: HashSet<uuid::Uuid> = HashSet::new();

    // Per-conversation state for the requesting user
    struct UserConvState {
        last_read_seq: i64,
        muted_until: Option<i64>,
    }
    let mut user_conv_states: HashMap<uuid::Uuid, UserConvState> = HashMap::new();

    for info in &conv_infos {
        let members_query = "SELECT user_id, last_read_seq, muted_until FROM conversation_members WHERE conversation_id = ?";
        let members_result = state
            .scylla
            .query_unpaged(members_query, (info.conversation_id,))
            .await
            .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

        let mut member_ids = Vec::new();
        if let Some(rows) = members_result.rows {
            for row in rows {
                let (member_id, last_read, muted): (uuid::Uuid, Option<i64>, Option<CqlTimestamp>) =
                    row.into_typed().map_err(|e| {
                        AppError::Database(format!("row deserialization failed: {}", e))
                    })?;

                if member_id == user_id.0 {
                    // Store the requesting user's read state for this conversation
                    user_conv_states.insert(
                        info.conversation_id,
                        UserConvState {
                            last_read_seq: last_read.unwrap_or(0),
                            muted_until: muted.map(|t| t.0),
                        },
                    );
                } else {
                    member_ids.push(member_id);
                    all_member_ids.insert(member_id);
                }
            }
        }
        conv_members.insert(info.conversation_id, member_ids);
    }

    // Third pass: fetch pin/archive settings from user_conversation_settings
    let settings_query = "SELECT conversation_id, is_pinned, pinned_at, is_archived FROM user_conversation_settings WHERE user_id = ?";
    let settings_result = state
        .scylla
        .query_unpaged(settings_query, (user_id.0,))
        .await
        .map_err(|e| AppError::Database(format!("scylla settings query failed: {}", e)))?;

    struct ConvSettings {
        is_pinned: bool,
        pinned_at: Option<i64>,
        is_archived: bool,
    }
    let mut conv_settings: HashMap<uuid::Uuid, ConvSettings> = HashMap::new();

    if let Some(rows) = settings_result.rows {
        for row in rows {
            let (conv_id, is_pinned, pinned_at, is_archived): (
                uuid::Uuid,
                Option<bool>,
                Option<CqlTimestamp>,
                Option<bool>,
            ) = row.into_typed().map_err(|e| {
                AppError::Database(format!("settings row deserialization failed: {}", e))
            })?;
            conv_settings.insert(
                conv_id,
                ConvSettings {
                    is_pinned: is_pinned.unwrap_or(false),
                    pinned_at: pinned_at.map(|t| t.0),
                    is_archived: is_archived.unwrap_or(false),
                },
            );
        }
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

    // Build final summaries with participants, filtering out archived unless requested
    let summaries: Vec<ConversationSummary> = conv_infos
        .into_iter()
        .filter_map(|info| {
            let settings = conv_settings.get(&info.conversation_id);
            let is_archived = settings.map(|s| s.is_archived).unwrap_or(false);

            // Skip archived conversations by default
            if is_archived {
                return None;
            }

            let user_state = user_conv_states.get(&info.conversation_id);
            let last_read_seq = user_state.map(|s| s.last_read_seq).unwrap_or(0);
            let muted_until = user_state.and_then(|s| s.muted_until);
            let unread_count = (info.last_sequence - last_read_seq).max(0);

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

            Some(ConversationSummary {
                conversation_id: info.conversation_id.to_string(),
                conversation_type: info.conversation_type,
                last_message_at: info.last_message_at,
                participants,
                last_sequence: info.last_sequence,
                last_read_seq,
                muted_until,
                unread_count,
                is_pinned: settings.map(|s| s.is_pinned).unwrap_or(false),
                pinned_at: settings.and_then(|s| s.pinned_at),
                is_archived: false,
            })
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

    // Query messages_by_conversation (DESC clustering order), including encrypted_content
    let msg_query = "SELECT message_id, sender_id, sequence_num, content_type, server_timestamp, encrypted_content FROM messages_by_conversation WHERE conversation_id = ? AND sequence_num < ? LIMIT ?";
    let result = state
        .scylla
        .query_unpaged(msg_query, (conversation_id.0, before_seq, limit))
        .await
        .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

    let mut messages = Vec::new();

    if let Some(rows) = result.rows {
        for row in rows {
            let (msg_id, sender_id, seq_num, content_type, server_ts, encrypted_content): (
                uuid::Uuid,
                uuid::Uuid,
                i64,
                i8,
                Option<CqlTimestamp>,
                Option<Vec<u8>>,
            ) = row
                .into_typed()
                .map_err(|e| AppError::Database(format!("row deserialization failed: {}", e)))?;

            // Decrypt and extract text from the stored protobuf envelope
            let text = match encrypted_content.as_deref().filter(|d| !d.is_empty()) {
                None => {
                    warn!(message_id = %msg_id, "No encrypted_content for message");
                    None
                }
                Some(data) => match crypto::decrypt(data, &state.encryption_key) {
                    Err(e) => {
                        warn!(message_id = %msg_id, "Decrypt failed: {}", e);
                        None
                    }
                    Ok(decrypted) => {
                        match <Envelope as prost::Message>::decode(decrypted.as_slice()) {
                            Err(e) => {
                                warn!(message_id = %msg_id, "Protobuf decode failed: {}", e);
                                None
                            }
                            Ok(env) => match env.payload {
                                Some(envelope::Payload::Message(msg)) if !msg.text.is_empty() => {
                                    Some(msg.text)
                                }
                                _ => {
                                    warn!(message_id = %msg_id, "No Message payload in envelope");
                                    None
                                }
                            },
                        }
                    }
                },
            };

            messages.push(MessageResponse {
                message_id: msg_id.to_string(),
                sender_id: sender_id.to_string(),
                sequence_num: seq_num,
                content_type,
                server_timestamp: server_ts.map(|t| t.0),
                text,
            });
        }
    }

    Ok(Json(messages))
}

// --- Mark Read ---

#[derive(Debug, Deserialize)]
pub struct MarkReadRequest {
    pub up_to_sequence: i64,
}

/// POST /api/v1/conversations/:id/read — mark conversation as read up to a sequence number
async fn mark_read(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
    Json(req): Json<MarkReadRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let conversation_id: ConversationId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid conversation_id".to_string()))?;

    if req.up_to_sequence < 0 {
        return Err(AppError::Validation(
            "up_to_sequence must be non-negative".to_string(),
        ));
    }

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

    // Update last_read_seq in conversation_members
    let update_query =
        "UPDATE conversation_members SET last_read_seq = ? WHERE conversation_id = ? AND user_id = ?";
    state
        .scylla
        .query_unpaged(
            update_query,
            (req.up_to_sequence, conversation_id.0, user_id.0),
        )
        .await
        .map_err(|e| AppError::Database(format!("failed to update last_read_seq: {}", e)))?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

/// DELETE /api/v1/conversations/:id — delete a conversation for all members
async fn delete_conversation(
    State(state): State<AppState>,
    extensions: Extensions,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let conversation_id: ConversationId = id
        .parse()
        .map_err(|_| AppError::Validation("invalid conversation_id".to_string()))?;

    // Verify the user is a member of this conversation
    let membership_query = "SELECT user_id FROM conversation_members WHERE conversation_id = ?";
    let membership_result = state
        .scylla
        .query_unpaged(membership_query, (conversation_id.0,))
        .await
        .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

    let member_ids: Vec<uuid::Uuid> = if let Some(rows) = membership_result.rows {
        let mut ids = Vec::new();
        for row in rows {
            let (mid,): (uuid::Uuid,) = row
                .into_typed()
                .map_err(|e| AppError::Database(format!("row deserialization failed: {}", e)))?;
            ids.push(mid);
        }
        ids
    } else {
        Vec::new()
    };

    if !member_ids.contains(&user_id.0) {
        return Err(AppError::Forbidden(
            "not a member of this conversation".to_string(),
        ));
    }

    // Remove user_conversations entries for ALL members
    // PK is (user_id, last_message_at, conversation_id) — must scan to find the row
    for mid in &member_ids {
        let uc_query =
            "SELECT last_message_at, conversation_id FROM user_conversations WHERE user_id = ?";
        let uc_result = state
            .scylla
            .query_unpaged(uc_query, (*mid,))
            .await
            .map_err(|e| AppError::Database(format!("scylla query failed: {}", e)))?;

        if let Some(rows) = uc_result.rows {
            for row in rows {
                let (last_msg_at, conv_id): (CqlTimestamp, uuid::Uuid) =
                    row.into_typed().map_err(|e| {
                        AppError::Database(format!("row deserialization failed: {}", e))
                    })?;
                if conv_id == conversation_id.0 {
                    let del_query = "DELETE FROM user_conversations WHERE user_id = ? AND last_message_at = ? AND conversation_id = ?";
                    state
                        .scylla
                        .query_unpaged(del_query, (*mid, last_msg_at, conv_id))
                        .await
                        .map_err(|e| {
                            AppError::Database(format!("failed to delete user_conversation: {}", e))
                        })?;
                }
            }
        }
    }

    // Remove all conversation_members
    let del_members_query = "DELETE FROM conversation_members WHERE conversation_id = ?";
    state
        .scylla
        .query_unpaged(del_members_query, (conversation_id.0,))
        .await
        .map_err(|e| AppError::Database(format!("failed to delete members: {}", e)))?;

    // Remove user_conversation_settings for all members
    for mid in &member_ids {
        let del_settings_query =
            "DELETE FROM user_conversation_settings WHERE user_id = ? AND conversation_id = ?";
        state
            .scylla
            .query_unpaged(del_settings_query, (*mid, conversation_id.0))
            .await
            .map_err(|e| AppError::Database(format!("failed to delete settings: {}", e)))?;
    }

    // Delete the conversation itself
    let del_conv_query = "DELETE FROM conversations WHERE conversation_id = ?";
    state
        .scylla
        .query_unpaged(del_conv_query, (conversation_id.0,))
        .await
        .map_err(|e| AppError::Database(format!("failed to delete conversation: {}", e)))?;

    // Notify all OTHER members in real-time via Kafka → connection-server → WebSocket
    let event_id = uuid::Uuid::now_v7().to_string();
    let envelope = Envelope {
        event_id: event_id.clone(),
        r#type: messenger_common::gen::EventType::GroupEvent as i32,
        conversation_id: conversation_id.to_string(),
        sender_id: user_id.to_string(),
        timestamp: chrono::Utc::now().timestamp_millis(),
        payload: Some(envelope::Payload::GroupEvent(GroupEventPayload {
            group_id: conversation_id.to_string(),
            event_type: messenger_common::gen::GroupEventType::GroupDeleted as i32,
            actor_id: user_id.to_string(),
            ..Default::default()
        })),
        server_meta: None,
    };
    let envelope_bytes = envelope.encode_to_vec();
    let outbound_prefix = &state.config.kafka.topic_messages_outbound_prefix;

    let mut redis = state.redis.clone();
    for mid in &member_ids {
        if *mid == user_id.0 {
            continue; // Skip the requester — they already removed it locally
        }
        let member_uid = UserId(*mid);
        let presence_key = redis_keys::presence(&member_uid);
        let presence_val: Option<String> = redis.get(&presence_key).await.unwrap_or(None);

        if let Some(val) = presence_val {
            // Extract server_id from presence value "server_id:timestamp"
            if let Some(server_id) = val.split(':').next() {
                let topic = format!("{}.{}", outbound_prefix, server_id);
                let key = mid.to_string();
                let record = FutureRecord::to(&topic).payload(&envelope_bytes).key(&key);
                if let Err((err, _)) = state
                    .kafka_producer
                    .send(record, Duration::from_secs(5))
                    .await
                {
                    warn!(
                        "Failed to notify user {} of conversation deletion: {:?}",
                        mid, err
                    );
                }
                debug!(
                    "Notified user {} of conversation {} deletion",
                    mid, conversation_id
                );
            }
        }
        // If offline, they'll just see it gone on next login/fetch
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}
