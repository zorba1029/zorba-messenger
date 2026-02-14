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
        // Check if user is online via user_server key (set by presence-server)
        let user_server_key = redis_keys::user_server(recipient_id);
        let server_id: Option<String> = redis.get(&user_server_key).await?;

        if let Some(server_id) = server_id {
            // User is online — route to their connection server
            self.route_to_online_user(recipient_id, &server_id, envelope_data)
                .await?;
        } else {
            // User is offline — add to offline queue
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
