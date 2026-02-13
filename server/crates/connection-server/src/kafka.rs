//! Kafka integration for message routing

use crate::server::ServerState;
use anyhow::Result;
use futures::StreamExt;
use messenger_common::{gen::Envelope, UserId};
use prost::Message as _;
use rdkafka::{
    config::RDKafkaLogLevel,
    consumer::{Consumer, StreamConsumer},
    producer::FutureProducer,
    ClientConfig, Message,
};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

pub struct KafkaService {
    state: ServerState,
    consumer: StreamConsumer,
}

impl Clone for KafkaService {
    fn clone(&self) -> Self {
        // For cloning, we'll create a new consumer with the same config
        // This is a workaround since StreamConsumer doesn't implement Clone
        panic!("KafkaService should not be cloned - use Arc instead");
    }
}

impl KafkaService {
    /// Create Kafka producer
    pub fn create_producer(config: &messenger_common::AppConfig) -> Result<FutureProducer> {
        let producer: FutureProducer = ClientConfig::new()
            .set("bootstrap.servers", config.kafka.brokers.join(","))
            .set("message.timeout.ms", "5000")
            .set("queue.buffering.max.messages", "100000")
            .set("queue.buffering.max.kbytes", "1048576")
            .set("batch.num.messages", "10000")
            .set_log_level(RDKafkaLogLevel::Debug)
            .create()?;

        Ok(producer)
    }

    /// Create Kafka consumer for this server's outbound topic
    pub async fn new(state: ServerState) -> Result<Self> {
        // Topic: messages.outbound.{server_id}
        let topic = format!(
            "{}.{}",
            state.config.kafka.topic_messages_outbound_prefix, state.server_id
        );

        let consumer: StreamConsumer = ClientConfig::new()
            .set("bootstrap.servers", state.config.kafka.brokers.join(","))
            .set("group.id", format!("conn-server-{}", state.server_id))
            .set("enable.auto.commit", "true")
            .set("auto.offset.reset", "latest")
            .set("session.timeout.ms", "6000")
            .set("enable.partition.eof", "false")
            .set_log_level(RDKafkaLogLevel::Debug)
            .create()?;

        // Subscribe to the topic
        consumer.subscribe(&[&topic])?;
        info!("Subscribed to Kafka topic: {}", topic);

        Ok(Self { state, consumer })
    }

    /// Run the Kafka consumer loop
    pub async fn run(&self) -> Result<()> {
        info!("Starting Kafka consumer loop");

        let mut message_stream = self.consumer.stream();

        while let Some(message) = message_stream.next().await {
            match message {
                Ok(borrowed_msg) => {
                    if let Some(payload) = borrowed_msg.payload() {
                        let key = borrowed_msg.key().map(|k| k.to_vec());
                        if let Err(e) = self.handle_outbound_message(payload, key.as_deref()).await
                        {
                            error!("Error handling outbound message: {}", e);
                        }
                    }
                }
                Err(e) => {
                    error!("Kafka consumer error: {}", e);
                }
            }
        }

        Ok(())
    }

    /// Handle a message from the outbound topic
    async fn handle_outbound_message(
        &self,
        payload: &[u8],
        recipient_key: Option<&[u8]>,
    ) -> Result<()> {
        // Decode protobuf envelope (for logging/debugging)
        let envelope = Envelope::decode(payload)?;

        // Use Kafka message key as recipient_id (set by routing service)
        let recipient_id: UserId = match recipient_key {
            Some(key) => {
                let key_str = std::str::from_utf8(key)
                    .map_err(|e| anyhow::anyhow!("Invalid recipient key encoding: {}", e))?;
                key_str
                    .parse()
                    .map_err(|e| anyhow::anyhow!("Invalid recipient_id in Kafka key: {}", e))?
            }
            None => {
                // Fallback: shouldn't happen in normal flow
                warn!("No Kafka message key, falling back to sender_id");
                envelope
                    .sender_id
                    .parse()
                    .map_err(|e| anyhow::anyhow!("Invalid sender_id: {}", e))?
            }
        };

        debug!(
            "Routing message to user {}: type={:?}",
            recipient_id, envelope.r#type
        );

        // Find the WebSocket sender for this user
        if let Some(tx) = self.state.connections.get(&recipient_id) {
            // Send the message to the WebSocket
            match tx.try_send(axum::extract::ws::Message::Binary(
                bytes::Bytes::copy_from_slice(payload),
            )) {
                Ok(()) => {
                    debug!("Message delivered to user {}", recipient_id);
                }
                Err(mpsc::error::TrySendError::Full(_)) => {
                    warn!(
                        "Channel full for user {}: slow consumer, dropping message",
                        recipient_id
                    );
                }
                Err(mpsc::error::TrySendError::Closed(_)) => {
                    warn!(
                        "Failed to send message to user {}: channel closed",
                        recipient_id
                    );
                    self.state.connections.remove(&recipient_id);
                }
            }
        } else {
            debug!("User {} not connected to this server", recipient_id);
            // User is not connected to this server - message will be handled by offline queue
        }

        Ok(())
    }
}
