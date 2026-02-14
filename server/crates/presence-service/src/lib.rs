//! Presence and typing indicator service (Redis-based, ephemeral)

use anyhow::Result;
use messenger_common::UserId;
use redis::aio::MultiplexedConnection;
use std::sync::Arc;

pub mod presence;
pub mod query;
pub mod routes;
pub mod typing;

pub use presence::PresenceStatus;
pub use typing::TypingIndicator;

/// Main presence service
pub struct PresenceService {
    redis: Arc<tokio::sync::Mutex<MultiplexedConnection>>,
}

impl PresenceService {
    /// Create a new presence service
    pub async fn new(redis_url: &str) -> Result<Self> {
        let client = redis::Client::open(redis_url)?;
        let redis = client.get_multiplexed_async_connection().await?;

        Ok(Self {
            redis: Arc::new(tokio::sync::Mutex::new(redis)),
        })
    }

    /// Set user as online
    pub async fn set_online(
        &self,
        user_id: UserId,
        server_id: &str,
        device_id: &str,
    ) -> Result<()> {
        presence::set_online(&self.redis, user_id, server_id, device_id).await
    }

    /// Set user as offline
    pub async fn set_offline(&self, user_id: UserId) -> Result<()> {
        presence::set_offline(&self.redis, user_id).await
    }

    /// Refresh presence TTL (called by heartbeat)
    pub async fn refresh_presence(&self, user_id: UserId) -> Result<()> {
        presence::refresh_presence(&self.redis, user_id).await
    }

    /// Get presence for a single user
    pub async fn get_presence(&self, user_id: UserId) -> Result<Option<PresenceStatus>> {
        presence::get_presence(&self.redis, user_id).await
    }

    /// Get presence for multiple users (batch)
    pub async fn get_presence_batch(
        &self,
        user_ids: &[UserId],
    ) -> Result<Vec<(UserId, Option<PresenceStatus>)>> {
        query::get_presence_batch(&self.redis, user_ids).await
    }

    /// Get server ID for a user (for message routing)
    pub async fn get_user_server(&self, user_id: UserId) -> Result<Option<String>> {
        presence::get_user_server(&self.redis, user_id).await
    }

    /// Start typing indicator
    pub async fn start_typing(
        &self,
        conversation_id: messenger_common::ConversationId,
        user_id: UserId,
    ) -> Result<()> {
        typing::start_typing(&self.redis, conversation_id, user_id).await
    }

    /// Stop typing indicator
    pub async fn stop_typing(
        &self,
        conversation_id: messenger_common::ConversationId,
        user_id: UserId,
    ) -> Result<()> {
        typing::stop_typing(&self.redis, conversation_id, user_id).await
    }

    /// Check if user is typing in a conversation
    pub async fn is_typing(
        &self,
        conversation_id: messenger_common::ConversationId,
        user_id: UserId,
    ) -> Result<bool> {
        typing::is_typing(&self.redis, conversation_id, user_id).await
    }
}
