//! Message routing to online/offline recipients

use crate::persistence::PersistenceService;
use anyhow::Result;
use messenger_common::{redis_keys, ConversationId, UserId};
use rdkafka::producer::{FutureProducer, FutureRecord};
use redis::AsyncCommands;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, info, warn};

/// Message routing service
pub struct RoutingService {
    kafka_producer: Arc<FutureProducer>,
    persistence: Arc<PersistenceService>,
    outbound_topic_prefix: String,
}

impl RoutingService {
    pub fn new(
        kafka_producer: Arc<FutureProducer>,
        persistence: Arc<PersistenceService>,
        outbound_topic_prefix: String,
    ) -> Self {
        Self {
            kafka_producer,
            persistence,
            outbound_topic_prefix,
        }
    }

    /// Route message to a recipient (online or offline)
    pub async fn route_to_recipient(
        &self,
        redis: &mut redis::aio::MultiplexedConnection,
        recipient_id: &UserId,
        conversation_id: &ConversationId,
        envelope_data: &[u8],
    ) -> Result<()> {
        // Check if user is online (presence in Redis)
        let presence_key = redis_keys::presence(recipient_id);
        let presence: Option<String> = redis.get(&presence_key).await?;

        if let Some(presence_val) = presence {
            // User is online - extract server_id from "server_id:timestamp"
            let parts: Vec<&str> = presence_val.split(':').collect();
            if let Some(&server_id) = parts.first() {
                // Send to Kafka outbound topic for this server
                self.route_to_online_user(recipient_id, server_id, envelope_data)
                    .await?;
            } else {
                warn!("Invalid presence format for user {}", recipient_id);
                self.route_to_offline_user(recipient_id, conversation_id, envelope_data)
                    .await?;
            }
        } else {
            // User is offline - add to offline queue
            self.route_to_offline_user(recipient_id, conversation_id, envelope_data)
                .await?;
        }

        Ok(())
    }

    /// Route to an online user via Kafka
    async fn route_to_online_user(
        &self,
        recipient_id: &UserId,
        server_id: &str,
        envelope_data: &[u8],
    ) -> Result<()> {
        // Topic: messages.outbound.{server_id}
        let topic = format!("{}.{}", self.outbound_topic_prefix, server_id);
        let recipient_id_str = recipient_id.to_string();

        let record = FutureRecord::to(&topic)
            .payload(envelope_data)
            .key(&recipient_id_str);

        match self
            .kafka_producer
            .send(record, Duration::from_secs(5))
            .await
        {
            Ok(_) => {
                debug!(
                    "Routed message to online user {} on server {}",
                    recipient_id, server_id
                );
                Ok(())
            }
            Err((err, _)) => {
                warn!("Failed to route to online user {}: {:?}", recipient_id, err);
                Err(anyhow::anyhow!("Kafka send failed: {:?}", err))
            }
        }
    }

    /// Route to an offline user via offline queue
    async fn route_to_offline_user(
        &self,
        recipient_id: &UserId,
        conversation_id: &ConversationId,
        envelope_data: &[u8],
    ) -> Result<()> {
        self.persistence
            .enqueue_offline_message(recipient_id, conversation_id, envelope_data)
            .await?;

        info!("Routed message to offline user {}", recipient_id);
        Ok(())
    }
}
