//! Presence tracking using Redis

use crate::server::ServerState;
use anyhow::Result;
use futures::StreamExt;
use messenger_common::{redis_keys, time::now_ms, UserId};
use redis::AsyncCommands;
use std::time::Duration;
use tracing::{debug, error};

#[derive(Clone)]
pub struct PresenceService {
    state: ServerState,
}

impl PresenceService {
    pub fn new(state: ServerState) -> Self {
        Self { state }
    }

    /// Set user as online and record which server they're on
    pub async fn set_online(&self, user_id: UserId, server_id: &str) -> Result<()> {
        let mut redis = self.state.redis.lock().await;

        // Key: presence:{user_id}
        let key = redis_keys::presence(&user_id);

        // Set online status with server_id and timestamp
        let value = format!("{}:{}", server_id, now_ms());

        // Set with TTL of 5 minutes (will be refreshed by heartbeat)
        let _: () = redis.set_ex(&key, value, 300).await?;

        debug!("Set user {} online on server {}", user_id, server_id);
        Ok(())
    }

    /// Set user as offline
    pub async fn set_offline(&self, user_id: UserId) -> Result<()> {
        let mut redis = self.state.redis.lock().await;

        // Key: presence:{user_id}
        let key = redis_keys::presence(&user_id);

        // Delete presence key
        let _: () = redis.del(&key).await?;

        // Set last_seen timestamp
        let last_seen_key = redis_keys::last_seen(&user_id);
        let _: () = redis.set(last_seen_key, now_ms()).await?;

        debug!("Set user {} offline", user_id);
        Ok(())
    }

    /// Refresh presence TTL (called by heartbeat)
    pub async fn refresh_presence(&self, user_id: UserId) -> Result<()> {
        let mut redis = self.state.redis.lock().await;

        let key = redis_keys::presence(&user_id);

        // Refresh TTL to 5 minutes
        let _: () = redis.expire(&key, 300).await?;

        debug!("Refreshed presence for user {}", user_id);
        Ok(())
    }

    /// Get server ID for a user (if online)
    #[allow(dead_code)]
    pub async fn get_user_server(&self, user_id: UserId) -> Result<Option<String>> {
        let mut redis = self.state.redis.lock().await;

        let key = redis_keys::presence(&user_id);
        let value: Option<String> = redis.get(&key).await?;

        if let Some(val) = value {
            // Parse server_id from "server_id:timestamp"
            let parts: Vec<&str> = val.split(':').collect();
            if let Some(server_id) = parts.first() {
                return Ok(Some(server_id.to_string()));
            }
        }

        Ok(None)
    }

    /// Subscribe to presence updates via Redis Pub/Sub and forward to connected clients
    pub async fn subscribe_presence_updates(&self) -> Result<()> {
        use messenger_common::gen::{
            envelope, Envelope, EventType, PresenceStatus, PresenceUpdate,
        };
        use prost::Message as _;

        // Create a separate Redis connection for Pub/Sub (can't share with regular commands)
        let redis_url = &self.state.config.redis.url;
        let client = redis::Client::open(redis_url.as_str())?;
        let mut pubsub = client.get_async_pubsub().await?;

        pubsub.subscribe("presence:updates").await?;
        debug!("Subscribed to presence:updates channel");

        let mut msg_stream = pubsub.on_message();

        while let Some(msg) = msg_stream.next().await {
            let payload: String = match msg.get_payload() {
                Ok(p) => p,
                Err(e) => {
                    error!("Failed to get presence update payload: {}", e);
                    continue;
                }
            };

            // Parse "user_id:status:timestamp"
            let parts: Vec<&str> = payload.splitn(3, ':').collect();
            if parts.len() != 3 {
                error!("Invalid presence update format: {}", payload);
                continue;
            }

            let user_id_str = parts[0];
            let status_str = parts[1];
            let timestamp: i64 = parts[2].parse().unwrap_or(0);

            let status = match status_str {
                "online" => PresenceStatus::Online,
                "offline" => PresenceStatus::Offline,
                _ => PresenceStatus::Unspecified,
            };

            let presence_update = PresenceUpdate {
                user_id: user_id_str.to_string(),
                status: status as i32,
                last_seen_at: timestamp,
                device_id: String::new(),
            };

            let envelope = Envelope {
                event_id: uuid::Uuid::now_v7().to_string(),
                r#type: EventType::PresenceUpdate as i32,
                conversation_id: String::new(),
                sender_id: user_id_str.to_string(),
                timestamp,
                server_meta: None,
                payload: Some(envelope::Payload::Presence(presence_update)),
            };

            let envelope_bytes = envelope.encode_to_vec();

            // Broadcast to all connected users except the one whose presence changed
            let changed_user_id: Option<UserId> = user_id_str.parse().ok();

            for entry in self.state.connections.iter() {
                if let Some(ref changed_id) = changed_user_id {
                    if entry.key() == changed_id {
                        continue;
                    }
                }
                if entry
                    .value()
                    .try_send(axum::extract::ws::Message::Binary(bytes::Bytes::from(
                        envelope_bytes.clone(),
                    )))
                    .is_err()
                {
                    debug!("Failed to forward presence update to {}", entry.key());
                }
            }

            debug!(
                "Broadcast presence update: {} is {}",
                user_id_str, status_str
            );
        }

        Ok(())
    }

    /// Run heartbeat loop to refresh presence for all connected users
    pub async fn run_heartbeat(self) -> Result<()> {
        // Spawn presence Pub/Sub subscriber as a background task
        let pubsub_self = self.clone();
        tokio::spawn(async move {
            if let Err(e) = pubsub_self.subscribe_presence_updates().await {
                error!("Presence Pub/Sub subscriber error: {}", e);
            }
        });

        let mut interval = tokio::time::interval(Duration::from_secs(120));

        loop {
            interval.tick().await;

            // Get all connected user IDs
            let user_ids: Vec<UserId> = self
                .state
                .connections
                .iter()
                .map(|entry| *entry.key())
                .collect();

            debug!("Refreshing presence for {} users", user_ids.len());

            // Refresh presence for each user
            for user_id in user_ids {
                if let Err(e) = self.refresh_presence(user_id).await {
                    error!("Failed to refresh presence for user {}: {}", user_id, e);
                }
            }
        }
    }
}
