//! Main message router implementation

use crate::{persistence::PersistenceService, routing::RoutingService, sequence};
use anyhow::Result;
use futures::StreamExt;
use messenger_common::{
    crypto,
    gen::{Envelope, EventType},
    AppConfig, ConversationId, UserId,
};
use prost::Message as _;
use rdkafka::{
    config::RDKafkaLogLevel,
    consumer::{Consumer, StreamConsumer},
    producer::FutureProducer,
    ClientConfig, Message,
};
use redis::aio::MultiplexedConnection;
use std::sync::Arc;
use tracing::{debug, error, info, warn};

pub struct MessageRouter {
    consumer: StreamConsumer,
    persistence: Arc<PersistenceService>,
    routing: Arc<RoutingService>,
    redis: Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    _config: AppConfig,
}

impl MessageRouter {
    pub async fn new(config: AppConfig) -> Result<Self> {
        // Initialize ScyllaDB
        let encryption_key = crypto::parse_key_from_base64(&config.encryption.aes_key_base64)?;
        let persistence = Arc::new(
            PersistenceService::new(
                &config.database.scylla_hosts,
                &config.database.scylla_keyspace,
                encryption_key,
            )
            .await?,
        );

        // Initialize Kafka producer
        let kafka_producer: FutureProducer = ClientConfig::new()
            .set("bootstrap.servers", config.kafka.brokers.join(","))
            .set("message.timeout.ms", "5000")
            .set_log_level(RDKafkaLogLevel::Debug)
            .create()?;

        let kafka_producer = Arc::new(kafka_producer);

        // Initialize routing service
        let routing = Arc::new(RoutingService::new(
            kafka_producer.clone(),
            persistence.clone(),
            config.kafka.topic_messages_outbound_prefix.clone(),
        ));

        // Initialize Redis
        let redis_client = redis::Client::open(config.redis.url.as_str())?;
        let redis = Arc::new(tokio::sync::Mutex::new(
            redis_client.get_multiplexed_async_connection().await?,
        ));

        // Initialize Kafka consumer for messages.inbound
        let consumer: StreamConsumer = ClientConfig::new()
            .set("bootstrap.servers", config.kafka.brokers.join(","))
            .set("group.id", &config.kafka.consumer_group_id)
            .set("enable.auto.commit", "true")
            .set("auto.offset.reset", "earliest")
            .set_log_level(RDKafkaLogLevel::Debug)
            .create()?;

        consumer.subscribe(&[&config.kafka.topic_messages_inbound])?;
        info!(
            "Subscribed to Kafka topic: {}",
            config.kafka.topic_messages_inbound
        );

        Ok(Self {
            consumer,
            persistence,
            routing,
            redis,
            _config: config,
        })
    }

    pub async fn run(self) -> Result<()> {
        info!("Message router started");

        let mut message_stream = self.consumer.stream();

        while let Some(message) = message_stream.next().await {
            match message {
                Ok(borrowed_msg) => {
                    if let Some(payload) = borrowed_msg.payload() {
                        let payload_vec = payload.to_vec();
                        if let Err(e) = self.process_message(&payload_vec).await {
                            error!("Error processing message: {}", e);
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

    async fn process_message(&self, payload: &[u8]) -> Result<()> {
        // Decode protobuf envelope
        let envelope = Envelope::decode(payload)?;

        debug!("Processing message type: {:?}", envelope.r#type);

        match envelope.r#type() {
            EventType::Send => self.handle_send(envelope, payload).await,
            EventType::Ack => {
                debug!("ACK received");
                Ok(())
            }
            EventType::DeliveryAck => {
                debug!("DELIVERY_ACK received");
                Ok(())
            }
            EventType::ReadReceipt => {
                debug!("READ_RECEIPT received");
                Ok(())
            }
            _ => {
                warn!("Unhandled event type: {:?}", envelope.r#type);
                Ok(())
            }
        }
    }

    async fn handle_send(&self, envelope: Envelope, envelope_data: &[u8]) -> Result<()> {
        // Parse IDs
        let conversation_id: ConversationId = envelope.conversation_id.parse()?;
        let sender_id: UserId = envelope.sender_id.parse()?;

        // Assign sequence number
        let mut redis = self.redis.lock().await;
        let sequence_num = sequence::next_sequence(&mut redis, &conversation_id).await?;
        drop(redis); // Release lock

        // Persist message to ScyllaDB
        self.persistence
            .persist_message(&envelope, &conversation_id, sequence_num)
            .await?;

        // Route to all conversation members except sender
        let members = self
            .persistence
            .get_conversation_members(&conversation_id)
            .await?;
        let mut redis = self.redis.lock().await;
        for member_id in members {
            if member_id != sender_id {
                self.routing
                    .route_to_recipient(&mut redis, &member_id, &conversation_id, envelope_data)
                    .await?;
            }
        }

        info!(
            "Processed SEND message from {} to conversation {} with seq {}",
            sender_id, conversation_id, sequence_num
        );

        Ok(())
    }
}
