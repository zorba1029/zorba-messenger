//! Main message router implementation

use crate::{persistence::PersistenceService, routing::RoutingService, sequence};
use anyhow::Result;
use futures::StreamExt;
use messenger_common::{
    crypto,
    gen::{envelope, Envelope, EventType, ReactionAction},
    AppConfig, ConversationId, MessageId, UserId,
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
                debug!("ACK received: no further processing needed (message already persisted and routed)");
                Ok(())
            }
            EventType::DeliveryAck => {
                debug!("Processing DELIVERY_ACK");
                self.handle_delivery_ack(envelope, payload).await
            }
            EventType::ReadReceipt => {
                debug!("Processing READ_RECEIPT");
                self.handle_read_receipt(envelope, payload).await
            }
            EventType::Edit => {
                debug!("Processing EDIT");
                self.handle_edit(envelope).await
            }
            EventType::Delete => {
                debug!("Processing DELETE");
                self.handle_delete(envelope).await
            }
            EventType::Reaction => {
                debug!("Processing REACTION");
                self.handle_reaction(envelope).await
            }
            EventType::CallSignal => {
                debug!("Processing CALL_SIGNAL");
                self.handle_call_signal(envelope, payload).await
            }
            EventType::SyncRequest => {
                debug!("Processing SYNC_REQUEST");
                self.handle_sync_request(envelope).await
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

        // Validate conversation exists
        if !self
            .persistence
            .validate_conversation_exists(&conversation_id)
            .await?
        {
            warn!(
                "Message rejected: conversation {} does not exist",
                conversation_id
            );
            return Err(anyhow::anyhow!("Conversation does not exist"));
        }

        // Validate sender is a member
        if !self
            .persistence
            .validate_membership(&conversation_id, &sender_id)
            .await?
        {
            warn!(
                "Message rejected: user {} is not a member of conversation {}",
                sender_id, conversation_id
            );
            return Err(anyhow::anyhow!(
                "Sender is not a member of the conversation"
            ));
        }

        // Assign sequence number
        let mut redis = self.redis.lock().await;
        let sequence_num = sequence::next_sequence(&mut redis, &conversation_id).await?;
        drop(redis); // Release lock

        // Persist message to ScyllaDB
        self.persistence
            .persist_message(&envelope, &conversation_id, sequence_num)
            .await?;

        // Get all conversation members (needed for metadata update + routing)
        let members = self
            .persistence
            .get_conversation_members(&conversation_id)
            .await?;

        // Update conversation metadata (last_message_at, last_sequence, user_conversations ordering)
        self.persistence
            .update_conversation_metadata(&conversation_id, sequence_num, &members)
            .await?;

        // Route to all conversation members except sender (skip blocked)
        let mut redis = self.redis.lock().await;
        for member_id in members {
            if member_id != sender_id {
                // Check if this recipient has blocked the sender
                let blocked_key = messenger_common::redis_keys::blocked_by(&member_id);
                let is_blocked: bool = redis::cmd("SISMEMBER")
                    .arg(&blocked_key)
                    .arg(sender_id.0.to_string())
                    .query_async(&mut *redis)
                    .await
                    .unwrap_or(false);

                if is_blocked {
                    debug!(
                        "Skipping delivery to {} — sender {} is blocked",
                        member_id, sender_id
                    );
                    continue;
                }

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

    async fn handle_delivery_ack(&self, envelope: Envelope, envelope_data: &[u8]) -> Result<()> {
        let conversation_id: ConversationId = envelope.conversation_id.parse()?;
        let ack_sender_id: UserId = envelope.sender_id.parse()?;

        // Route DELIVERY_ACK to all other members (the original message sender)
        let members = self
            .persistence
            .get_conversation_members(&conversation_id)
            .await?;
        let mut redis = self.redis.lock().await;
        for member_id in members {
            if member_id != ack_sender_id {
                self.routing
                    .route_to_recipient(&mut redis, &member_id, &conversation_id, envelope_data)
                    .await?;
            }
        }

        info!(
            "Routed DELIVERY_ACK from {} in conversation {}",
            ack_sender_id, conversation_id
        );
        Ok(())
    }

    async fn handle_read_receipt(&self, envelope: Envelope, envelope_data: &[u8]) -> Result<()> {
        let conversation_id: ConversationId = envelope.conversation_id.parse()?;
        let reader_id: UserId = envelope.sender_id.parse()?;

        // Update last_read_seq if server_meta has sequence_num
        if let Some(ref server_meta) = envelope.server_meta {
            if server_meta.sequence_num > 0 {
                self.persistence
                    .update_last_read_seq(&conversation_id, &reader_id, server_meta.sequence_num)
                    .await?;
            }
        }

        // Route READ_RECEIPT to all other members (the original sender)
        let members = self
            .persistence
            .get_conversation_members(&conversation_id)
            .await?;
        let mut redis = self.redis.lock().await;
        for member_id in members {
            if member_id != reader_id {
                self.routing
                    .route_to_recipient(&mut redis, &member_id, &conversation_id, envelope_data)
                    .await?;
            }
        }

        info!(
            "Routed READ_RECEIPT from {} in conversation {}",
            reader_id, conversation_id
        );
        Ok(())
    }

    /// 48-hour edit/delete window in milliseconds
    const EDIT_DELETE_WINDOW_MS: i64 = 48 * 60 * 60 * 1000;

    async fn handle_edit(&self, envelope: Envelope) -> Result<()> {
        let conversation_id: ConversationId = envelope.conversation_id.parse()?;
        let sender_id: UserId = envelope.sender_id.parse()?;

        // Extract EditPayload from oneof
        let edit_payload = match &envelope.payload {
            Some(envelope::Payload::Edit(ep)) => ep,
            _ => {
                warn!("EDIT envelope missing EditPayload");
                return Err(anyhow::anyhow!("Missing EditPayload"));
            }
        };

        // Resolve message_id -> sequence_num
        let message_id: MessageId = edit_payload.message_id.parse()?;
        let sequence_num = self
            .persistence
            .get_sequence_by_message_id(&conversation_id, &message_id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Message not found: {}", message_id))?;

        // Validate: sender == original message sender
        let original_sender = self
            .persistence
            .get_message_sender(&conversation_id, sequence_num)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Could not find sender for message"))?;
        if original_sender != sender_id {
            warn!(
                "EDIT rejected: sender {} is not the original sender {}",
                sender_id, original_sender
            );
            return Err(anyhow::anyhow!(
                "Only the original sender can edit a message"
            ));
        }

        // Validate: within 48-hour window
        let original_timestamp = self
            .persistence
            .get_message_timestamp(&conversation_id, sequence_num)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Could not find timestamp for message"))?;
        let now_ms = edit_payload.edited_at;
        if now_ms - original_timestamp > Self::EDIT_DELETE_WINDOW_MS {
            warn!("EDIT rejected: message is older than 48 hours");
            return Err(anyhow::anyhow!("Cannot edit messages older than 48 hours"));
        }

        // Encrypt new content
        let new_content = edit_payload
            .new_content
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("EditPayload missing new_content"))?;
        let plaintext = prost::Message::encode_to_vec(new_content);
        let encrypted_content = crypto::encrypt(&plaintext, self.persistence.encryption_key())?;

        // Update in ScyllaDB
        self.persistence
            .update_message_content(&conversation_id, sequence_num, encrypted_content)
            .await?;

        // Broadcast to all conversation members except sender
        let envelope_data = prost::Message::encode_to_vec(&envelope);
        let members = self
            .persistence
            .get_conversation_members(&conversation_id)
            .await?;
        let mut redis = self.redis.lock().await;
        for member_id in members {
            if member_id != sender_id {
                self.routing
                    .route_to_recipient(&mut redis, &member_id, &conversation_id, &envelope_data)
                    .await?;
            }
        }

        info!(
            "Processed EDIT from {} for message {} in conversation {}",
            sender_id, message_id, conversation_id
        );
        Ok(())
    }

    async fn handle_delete(&self, envelope: Envelope) -> Result<()> {
        let conversation_id: ConversationId = envelope.conversation_id.parse()?;
        let sender_id: UserId = envelope.sender_id.parse()?;

        // Extract DeletePayload from oneof
        let delete_payload = match &envelope.payload {
            Some(envelope::Payload::Delete(dp)) => dp,
            _ => {
                warn!("DELETE envelope missing DeletePayload");
                return Err(anyhow::anyhow!("Missing DeletePayload"));
            }
        };

        // Resolve message_id -> sequence_num
        let message_id: MessageId = delete_payload.message_id.parse()?;
        let sequence_num = self
            .persistence
            .get_sequence_by_message_id(&conversation_id, &message_id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Message not found: {}", message_id))?;

        if delete_payload.delete_for_everyone {
            // Validate: sender == original message sender
            let original_sender = self
                .persistence
                .get_message_sender(&conversation_id, sequence_num)
                .await?
                .ok_or_else(|| anyhow::anyhow!("Could not find sender for message"))?;
            if original_sender != sender_id {
                warn!(
                    "DELETE rejected: sender {} is not the original sender {}",
                    sender_id, original_sender
                );
                return Err(anyhow::anyhow!(
                    "Only the original sender can delete a message for everyone"
                ));
            }

            // Validate: within 48-hour window
            let original_timestamp = self
                .persistence
                .get_message_timestamp(&conversation_id, sequence_num)
                .await?
                .ok_or_else(|| anyhow::anyhow!("Could not find timestamp for message"))?;
            let now_ms = delete_payload.deleted_at;
            if now_ms - original_timestamp > Self::EDIT_DELETE_WINDOW_MS {
                warn!("DELETE rejected: message is older than 48 hours");
                return Err(anyhow::anyhow!(
                    "Cannot delete messages older than 48 hours for everyone"
                ));
            }

            // Soft delete in ScyllaDB
            self.persistence
                .soft_delete_message(&conversation_id, sequence_num)
                .await?;

            // Broadcast to all conversation members except sender
            let envelope_data = prost::Message::encode_to_vec(&envelope);
            let members = self
                .persistence
                .get_conversation_members(&conversation_id)
                .await?;
            let mut redis = self.redis.lock().await;
            for member_id in members {
                if member_id != sender_id {
                    self.routing
                        .route_to_recipient(
                            &mut redis,
                            &member_id,
                            &conversation_id,
                            &envelope_data,
                        )
                        .await?;
                }
            }

            info!(
                "Processed DELETE_FOR_ALL from {} for message {} in conversation {}",
                sender_id, message_id, conversation_id
            );
        } else {
            // Delete for me only
            self.persistence
                .delete_message_for_user(&conversation_id, sequence_num, &sender_id)
                .await?;

            info!(
                "Processed DELETE_FOR_ME from {} for message {} in conversation {}",
                sender_id, message_id, conversation_id
            );
        }

        Ok(())
    }

    async fn handle_reaction(&self, envelope: Envelope) -> Result<()> {
        let conversation_id: ConversationId = envelope.conversation_id.parse()?;
        let sender_id: UserId = envelope.sender_id.parse()?;

        // Extract ReactionPayload from oneof
        let reaction_payload = match &envelope.payload {
            Some(envelope::Payload::Reaction(rp)) => rp,
            _ => {
                warn!("REACTION envelope missing ReactionPayload");
                return Err(anyhow::anyhow!("Missing ReactionPayload"));
            }
        };

        // Resolve message_id -> sequence_num
        let message_id: MessageId = reaction_payload.message_id.parse()?;
        let sequence_num = self
            .persistence
            .get_sequence_by_message_id(&conversation_id, &message_id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Message not found: {}", message_id))?;

        // Validate: sender is conversation member
        if !self
            .persistence
            .validate_membership(&conversation_id, &sender_id)
            .await?
        {
            warn!(
                "REACTION rejected: user {} is not a member of conversation {}",
                sender_id, conversation_id
            );
            return Err(anyhow::anyhow!(
                "Sender is not a member of the conversation"
            ));
        }

        // Apply reaction
        match ReactionAction::try_from(reaction_payload.action) {
            Ok(ReactionAction::ReactionAdd) => {
                self.persistence
                    .add_reaction(
                        &conversation_id,
                        sequence_num,
                        &reaction_payload.emoji,
                        &sender_id,
                    )
                    .await?;
            }
            Ok(ReactionAction::ReactionRemove) => {
                self.persistence
                    .remove_reaction(
                        &conversation_id,
                        sequence_num,
                        &reaction_payload.emoji,
                        &sender_id,
                    )
                    .await?;
            }
            _ => {
                warn!("REACTION has unspecified action");
                return Err(anyhow::anyhow!("Unspecified reaction action"));
            }
        }

        // Broadcast to all conversation members except sender
        let envelope_data = prost::Message::encode_to_vec(&envelope);
        let members = self
            .persistence
            .get_conversation_members(&conversation_id)
            .await?;
        let mut redis = self.redis.lock().await;
        for member_id in members {
            if member_id != sender_id {
                self.routing
                    .route_to_recipient(&mut redis, &member_id, &conversation_id, &envelope_data)
                    .await?;
            }
        }

        info!(
            "Processed REACTION from {} on message {} in conversation {}",
            sender_id, message_id, conversation_id
        );
        Ok(())
    }

    async fn handle_call_signal(&self, envelope: Envelope, envelope_data: &[u8]) -> Result<()> {
        let sender_id: UserId = envelope.sender_id.parse()?;

        // Extract target user from CallSignalPayload
        let target_user_id = match &envelope.payload {
            Some(envelope::Payload::CallSignal(ref signal)) => {
                let target: UserId = signal.target_user_id.parse()?;
                target
            }
            _ => {
                warn!("CALL_SIGNAL missing payload");
                return Err(anyhow::anyhow!("Missing call signal payload"));
            }
        };

        // Route directly to target user (calls are ephemeral, no persistence)
        let mut redis = self.redis.lock().await;
        self.routing
            .route_to_recipient(
                &mut redis,
                &target_user_id,
                &ConversationId::new(),
                envelope_data,
            )
            .await?;

        info!(
            "Relayed CALL_SIGNAL from {} to {}",
            sender_id, target_user_id
        );
        Ok(())
    }

    async fn handle_sync_request(&self, envelope: Envelope) -> Result<()> {
        let sender_id: UserId = envelope.sender_id.parse()?;

        // Extract SyncRequestPayload
        let sync_payload = match &envelope.payload {
            Some(envelope::Payload::SyncRequest(sp)) => sp,
            _ => {
                warn!("SYNC_REQUEST missing SyncRequestPayload");
                return Err(anyhow::anyhow!("Missing SyncRequestPayload"));
            }
        };

        let batch_size = if sync_payload.batch_size > 0 {
            sync_payload.batch_size.min(100) as i32
        } else {
            100i32
        };

        let mut total_synced = 0u32;
        let mut redis = self.redis.lock().await;

        for (conv_id_str, last_seq) in &sync_payload.last_sequences {
            let conversation_id: ConversationId = match conv_id_str.parse::<ConversationId>() {
                Ok(id) => id,
                Err(_) => {
                    warn!("SYNC_REQUEST: invalid conversation_id: {}", conv_id_str);
                    continue;
                }
            };

            // Verify sender is a member
            if !self
                .persistence
                .validate_membership(&conversation_id, &sender_id)
                .await?
            {
                debug!(
                    "SYNC_REQUEST: user {} not a member of {}, skipping",
                    sender_id, conversation_id
                );
                continue;
            }

            // Query messages newer than last_seq
            let messages = self
                .persistence
                .get_messages_after_sequence(&conversation_id, *last_seq, batch_size)
                .await?;

            // Send each message back to the requester
            for msg_data in &messages {
                self.routing
                    .route_to_recipient(&mut redis, &sender_id, &conversation_id, msg_data)
                    .await?;
            }

            total_synced += messages.len() as u32;
        }

        info!(
            "Processed SYNC_REQUEST from {}: synced {} messages across {} conversations",
            sender_id,
            total_synced,
            sync_payload.last_sequences.len()
        );
        Ok(())
    }
}
