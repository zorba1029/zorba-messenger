//! ScyllaDB persistence layer

use anyhow::Result;
use messenger_common::{crypto, gen::Envelope, ConversationId, MessageId, UserId};
use scylla::{Session, SessionBuilder};
use std::sync::Arc;
use tracing::{debug, info};

/// ScyllaDB persistence service
pub struct PersistenceService {
    session: Arc<Session>,
    encryption_key: [u8; 32],
}

impl PersistenceService {
    /// Create a new persistence service
    pub async fn new(
        scylla_hosts: &[String],
        keyspace: &str,
        encryption_key: [u8; 32],
    ) -> Result<Self> {
        let session: Session = SessionBuilder::new()
            .known_nodes(scylla_hosts)
            .build()
            .await?;

        // Use the keyspace
        session.use_keyspace(keyspace, false).await?;

        info!("Connected to ScyllaDB with keyspace: {}", keyspace);

        Ok(Self {
            session: Arc::new(session),
            encryption_key,
        })
    }

    /// Persist a message to messages_by_conversation table
    pub async fn persist_message(
        &self,
        envelope: &Envelope,
        conversation_id: &ConversationId,
        sequence_num: i64,
    ) -> Result<()> {
        // Extract message ID
        let message_id: MessageId = envelope.event_id.parse()?;
        let sender_id: UserId = envelope.sender_id.parse()?;

        // Serialize and encrypt envelope as placeholder for message content
        let plaintext = prost::Message::encode_to_vec(envelope);
        let encrypted_content = crypto::encrypt(&plaintext, &self.encryption_key)?;

        // Insert into messages_by_conversation table
        let query = r#"
            INSERT INTO messages_by_conversation (
                conversation_id, sequence_num, message_id, sender_id,
                content_type, encrypted_content, server_timestamp
            ) VALUES (?, ?, ?, ?, ?, ?, currentTimestamp())
        "#;

        self.session
            .query_unpaged(
                query,
                (
                    conversation_id.0,
                    sequence_num,
                    message_id.0,
                    sender_id.0,
                    0i8, // content_type: 0=text
                    encrypted_content,
                ),
            )
            .await?;

        debug!(
            "Persisted message {} to conversation {} with seq {}",
            message_id, conversation_id, sequence_num
        );

        Ok(())
    }

    /// Get all members of a conversation
    pub async fn get_conversation_members(
        &self,
        conversation_id: &ConversationId,
    ) -> Result<Vec<UserId>> {
        let query = "SELECT user_id FROM conversation_members WHERE conversation_id = ?";
        let result = self
            .session
            .query_unpaged(query, (conversation_id.0,))
            .await?;
        let mut members = Vec::new();
        if let Some(rows) = result.rows {
            for row in rows {
                let (user_id,): (uuid::Uuid,) = row.into_typed()?;
                members.push(UserId(user_id));
            }
        }
        Ok(members)
    }

    /// Add message to offline queue for a recipient
    pub async fn enqueue_offline_message(
        &self,
        recipient_id: &UserId,
        conversation_id: &ConversationId,
        envelope_data: &[u8],
    ) -> Result<()> {
        let query = r#"
            INSERT INTO offline_queue (
                recipient_id, created_at, conversation_id, envelope_data
            ) VALUES (?, currentTimestamp(), ?, ?)
        "#;

        self.session
            .query_unpaged(query, (recipient_id.0, conversation_id.0, envelope_data))
            .await?;

        debug!("Enqueued offline message for user {}", recipient_id);

        Ok(())
    }

    /// Update last_read_seq for a user in a conversation
    pub async fn update_last_read_seq(
        &self,
        conversation_id: &ConversationId,
        user_id: &UserId,
        sequence_num: i64,
    ) -> Result<()> {
        let query =
            "UPDATE conversation_members SET last_read_seq = ? WHERE conversation_id = ? AND user_id = ?";
        self.session
            .query_unpaged(query, (sequence_num, conversation_id.0, user_id.0))
            .await?;
        debug!(
            "Updated last_read_seq to {} for user {} in conversation {}",
            sequence_num, user_id, conversation_id
        );
        Ok(())
    }

    /// Check if a conversation exists
    pub async fn validate_conversation_exists(
        &self,
        conversation_id: &ConversationId,
    ) -> Result<bool> {
        let query = "SELECT conversation_id FROM conversations WHERE conversation_id = ?";
        let result = self
            .session
            .query_unpaged(query, (conversation_id.0,))
            .await?;
        Ok(result.rows.is_some_and(|rows| !rows.is_empty()))
    }

    /// Check if a user is a member of a conversation
    pub async fn validate_membership(
        &self,
        conversation_id: &ConversationId,
        user_id: &UserId,
    ) -> Result<bool> {
        let query =
            "SELECT user_id FROM conversation_members WHERE conversation_id = ? AND user_id = ?";
        let result = self
            .session
            .query_unpaged(query, (conversation_id.0, user_id.0))
            .await?;
        Ok(result.rows.is_some_and(|rows| !rows.is_empty()))
    }
}
