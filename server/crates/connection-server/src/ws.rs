//! WebSocket connection handler

use crate::{keepalive, presence::PresenceService, server::ServerState};
use axum::extract::ws::{Message, WebSocket};
use axum::{
    extract::{State, WebSocketUpgrade},
    response::Response,
};
use bytes::Bytes;
use futures::{SinkExt, StreamExt};
use messenger_common::{gen::Envelope, UserId};
use prost::Message as _;
use rdkafka::producer::FutureRecord;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

/// Handle WebSocket upgrade request
pub async fn handle_websocket(ws: WebSocketUpgrade, State(state): State<ServerState>) -> Response {
    ws.on_upgrade(move |socket| handle_connection(socket, state))
}

/// Handle a single WebSocket connection
async fn handle_connection(socket: WebSocket, state: ServerState) {
    let (mut ws_tx, mut ws_rx) = socket.split();

    // Wait for authentication message (first message must be JWT token as Text frame)
    let user_id = match authenticate(&mut ws_rx, &state.config.auth.jwt_secret).await {
        Ok(id) => id,
        Err(e) => {
            error!("Authentication failed: {}", e);
            return;
        }
    };

    info!("User {} connected", user_id);

    // Create bounded channel for outbound messages (backpressure at 1000)
    let (tx, mut rx) = mpsc::channel(1000);

    // Register connection
    state.connections.insert(user_id, tx.clone());

    // Update presence to online
    let presence_service = PresenceService::new(state.clone());
    if let Err(e) = presence_service.set_online(user_id, &state.server_id).await {
        error!("Failed to set presence online: {}", e);
    }

    // Shared pong-received flag for keepalive detection
    let pong_received = Arc::new(AtomicBool::new(true));

    // Spawn task to send messages from channel to WebSocket
    let mut send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_tx.send(Message::Binary(Bytes::from(msg))).await.is_err() {
                break;
            }
        }
    });

    // Spawn keepalive task with pong detection
    let keepalive_tx = tx.clone();
    let pong_received_keepalive = pong_received.clone();
    let mut keepalive_task = tokio::spawn(async move {
        keepalive::run_keepalive(keepalive_tx, pong_received_keepalive).await;
    });

    // Handle incoming messages from WebSocket
    let state_clone = state.clone();
    let pong_received_recv = pong_received.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_rx.next().await {
            match msg {
                Message::Binary(data) => {
                    if let Err(e) = handle_message(&state_clone, user_id, data.to_vec()).await {
                        error!("Error handling message: {}", e);
                    }
                }
                Message::Pong(_) => {
                    debug!("Received pong from {}", user_id);
                    pong_received_recv.store(true, Ordering::Release);
                }
                Message::Close(_) => {
                    info!("Client {} requested close", user_id);
                    break;
                }
                _ => {
                    warn!("Unexpected message type from {}", user_id);
                }
            }
        }
    });

    // Wait for any task to complete
    tokio::select! {
        _ = (&mut send_task) => {
            debug!("Send task completed for {}", user_id);
            recv_task.abort();
            keepalive_task.abort();
        }
        _ = (&mut recv_task) => {
            debug!("Recv task completed for {}", user_id);
            send_task.abort();
            keepalive_task.abort();
        }
        _ = (&mut keepalive_task) => {
            debug!("Keepalive task completed for {}", user_id);
            send_task.abort();
            recv_task.abort();
        }
    }

    // Cleanup: remove connection and set offline
    state.connections.remove(&user_id);
    if let Err(e) = presence_service.set_offline(user_id).await {
        error!("Failed to set presence offline: {}", e);
    }

    info!("User {} disconnected", user_id);
}

/// Authenticate the WebSocket connection
/// Client must send JWT token as first Text frame
async fn authenticate<S>(ws_rx: &mut S, jwt_secret: &str) -> Result<UserId, String>
where
    S: StreamExt<Item = Result<Message, axum::Error>> + Unpin,
{
    // Wait for first message with timeout
    let msg = tokio::time::timeout(Duration::from_secs(10), ws_rx.next())
        .await
        .map_err(|_| "Authentication timeout".to_string())?
        .ok_or_else(|| "Connection closed before auth".to_string())?
        .map_err(|e| format!("WebSocket error: {}", e))?;

    match msg {
        Message::Text(token) => {
            let token = token.trim();
            let claims = messenger_auth_service::jwt::validate_token(token, jwt_secret)
                .map_err(|e| format!("JWT validation failed: {}", e))?;

            let user_id: UserId = claims
                .sub
                .parse()
                .map_err(|e| format!("Invalid user_id in token: {}", e))?;

            Ok(user_id)
        }
        _ => Err("First message must be text (JWT token)".to_string()),
    }
}

/// Handle a single message from client
async fn handle_message(state: &ServerState, user_id: UserId, data: Vec<u8>) -> anyhow::Result<()> {
    // Decode protobuf envelope
    let envelope = Envelope::decode(&data[..])?;

    debug!(
        "Received message from user {}: type={:?}",
        user_id, envelope.r#type
    );

    // Publish to Kafka messages.inbound topic
    let topic = &state.config.kafka.topic_messages_inbound;
    let user_id_str = user_id.to_string();
    let record = FutureRecord::to(topic).payload(&data).key(&user_id_str);

    match state
        .kafka_producer
        .send(record, Duration::from_secs(5))
        .await
    {
        Ok(_) => {
            debug!("Message sent to Kafka from user {}", user_id);
            Ok(())
        }
        Err((err, _)) => {
            error!("Failed to send message to Kafka: {:?}", err);
            Err(anyhow::anyhow!("Kafka send failed: {:?}", err))
        }
    }
}
