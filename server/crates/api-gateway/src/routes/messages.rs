//! Message action routes — edit, delete, reactions
//!
//! These endpoints create Envelope protobuf messages and publish them to Kafka
//! so the message-router processes them asynchronously.

use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
    http::{Extensions, StatusCode},
    routing::{delete, post, put},
    Json, Router,
};
use messenger_common::gen::{
    envelope::Payload, DeletePayload, EditPayload, Envelope, EventType, MessageContent,
    ReactionAction, ReactionPayload,
};
use messenger_common::{AppError, EventId, UserId};
use prost::Message as ProstMessage;
use rdkafka::producer::{FutureProducer, FutureRecord};
use serde::Deserialize;
use std::time::Duration;

/// Message action routes
pub fn message_action_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/conversations/{conv_id}/messages/{msg_id}",
            put(edit_message).delete(delete_message),
        )
        .route(
            "/conversations/{conv_id}/messages/{msg_id}/reactions",
            post(add_reaction),
        )
        .route(
            "/conversations/{conv_id}/messages/{msg_id}/reactions/{emoji}",
            delete(remove_reaction),
        )
}

#[derive(Debug, Deserialize)]
struct EditRequest {
    text: String,
}

#[derive(Debug, Deserialize)]
struct DeleteQuery {
    for_everyone: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct ReactionRequest {
    emoji: String,
}

/// PUT /conversations/:conv_id/messages/:msg_id — edit message
async fn edit_message(
    State(state): State<AppState>,
    extensions: Extensions,
    Path((conv_id, msg_id)): Path<(String, String)>,
    Json(req): Json<EditRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    if req.text.is_empty() {
        return Err(AppError::Validation("text cannot be empty".to_string()));
    }

    let now = chrono::Utc::now().timestamp_millis();

    let envelope = Envelope {
        event_id: EventId::new().to_string(),
        r#type: EventType::Edit as i32,
        conversation_id: conv_id.clone(),
        sender_id: user_id.to_string(),
        timestamp: now,
        server_meta: None,
        payload: Some(Payload::Edit(EditPayload {
            message_id: msg_id,
            new_content: Some(MessageContent {
                text: req.text,
                content_type: "text/plain".to_string(),
                ..Default::default()
            }),
            edited_at: now,
        })),
    };

    let bytes = envelope.encode_to_vec();
    publish_to_kafka(
        &state.kafka_producer,
        &state.config.kafka.topic_messages_inbound,
        &conv_id,
        &bytes,
    )
    .await?;

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({"status": "accepted"})),
    ))
}

/// DELETE /conversations/:conv_id/messages/:msg_id — delete message
async fn delete_message(
    State(state): State<AppState>,
    extensions: Extensions,
    Path((conv_id, msg_id)): Path<(String, String)>,
    Query(query): Query<DeleteQuery>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let now = chrono::Utc::now().timestamp_millis();

    let envelope = Envelope {
        event_id: EventId::new().to_string(),
        r#type: EventType::Delete as i32,
        conversation_id: conv_id.clone(),
        sender_id: user_id.to_string(),
        timestamp: now,
        server_meta: None,
        payload: Some(Payload::Delete(DeletePayload {
            message_id: msg_id,
            delete_for_everyone: query.for_everyone.unwrap_or(false),
            deleted_at: now,
        })),
    };

    let bytes = envelope.encode_to_vec();
    publish_to_kafka(
        &state.kafka_producer,
        &state.config.kafka.topic_messages_inbound,
        &conv_id,
        &bytes,
    )
    .await?;

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({"status": "accepted"})),
    ))
}

/// POST /conversations/:conv_id/messages/:msg_id/reactions — add reaction
async fn add_reaction(
    State(state): State<AppState>,
    extensions: Extensions,
    Path((conv_id, msg_id)): Path<(String, String)>,
    Json(req): Json<ReactionRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    if req.emoji.is_empty() {
        return Err(AppError::Validation("emoji cannot be empty".to_string()));
    }

    let now = chrono::Utc::now().timestamp_millis();

    let envelope = Envelope {
        event_id: EventId::new().to_string(),
        r#type: EventType::Reaction as i32,
        conversation_id: conv_id.clone(),
        sender_id: user_id.to_string(),
        timestamp: now,
        server_meta: None,
        payload: Some(Payload::Reaction(ReactionPayload {
            message_id: msg_id,
            emoji: req.emoji,
            action: ReactionAction::ReactionAdd as i32,
        })),
    };

    let bytes = envelope.encode_to_vec();
    publish_to_kafka(
        &state.kafka_producer,
        &state.config.kafka.topic_messages_inbound,
        &conv_id,
        &bytes,
    )
    .await?;

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({"status": "accepted"})),
    ))
}

/// DELETE /conversations/:conv_id/messages/:msg_id/reactions/:emoji — remove reaction
async fn remove_reaction(
    State(state): State<AppState>,
    extensions: Extensions,
    Path((conv_id, msg_id, emoji)): Path<(String, String, String)>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let user_id = extensions
        .get::<UserId>()
        .ok_or_else(|| AppError::Unauthorized("missing user context".to_string()))?;

    let now = chrono::Utc::now().timestamp_millis();

    let envelope = Envelope {
        event_id: EventId::new().to_string(),
        r#type: EventType::Reaction as i32,
        conversation_id: conv_id.clone(),
        sender_id: user_id.to_string(),
        timestamp: now,
        server_meta: None,
        payload: Some(Payload::Reaction(ReactionPayload {
            message_id: msg_id,
            emoji,
            action: ReactionAction::ReactionRemove as i32,
        })),
    };

    let bytes = envelope.encode_to_vec();
    publish_to_kafka(
        &state.kafka_producer,
        &state.config.kafka.topic_messages_inbound,
        &conv_id,
        &bytes,
    )
    .await?;

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({"status": "accepted"})),
    ))
}

/// Publish a serialized envelope to Kafka
async fn publish_to_kafka(
    producer: &FutureProducer,
    topic: &str,
    key: &str,
    payload: &[u8],
) -> Result<(), AppError> {
    let record = FutureRecord::to(topic).key(key).payload(payload);
    producer
        .send(record, Duration::from_secs(5))
        .await
        .map_err(|(e, _)| AppError::Kafka(format!("failed to publish: {}", e)))?;
    Ok(())
}
