//! ScyllaDB persistence layer

use anyhow::Result;
use messenger_common::{crypto, gen::Envelope, ConversationId, MessageId, UserId};
use scylla::{Session, SessionBuilder};
use std::collections::{HashMap, HashSet};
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

    /// Update conversation metadata after a new message is persisted.
    /// Updates `conversations` table (last_message_at, last_sequence) and
    /// re-inserts `user_conversations` rows so conversation list ordering is correct.
    pub async fn update_conversation_metadata(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
        members: &[UserId],
    ) -> Result<()> {
        let now = scylla::frame::value::CqlTimestamp(chrono::Utc::now().timestamp_millis());

        // 1. Update conversations table
        let update_conv = "UPDATE conversations SET last_message_at = ?, last_sequence = ? WHERE conversation_id = ?";
        self.session
            .query_unpaged(update_conv, (now, sequence_num, conversation_id.0))
            .await?;

        // 2. For each member: delete old user_conversations row and insert new one.
        // PK is (user_id, last_message_at, conversation_id) — must find old last_message_at to delete.
        for member in members {
            let find_query = "SELECT last_message_at FROM user_conversations WHERE user_id = ? AND conversation_id = ? ALLOW FILTERING";
            let result = self
                .session
                .query_unpaged(find_query, (member.0, conversation_id.0))
                .await?;

            if let Some(rows) = result.rows {
                for row in rows {
                    let (old_ts,): (scylla::frame::value::CqlTimestamp,) = row.into_typed()?;
                    let del_query = "DELETE FROM user_conversations WHERE user_id = ? AND last_message_at = ? AND conversation_id = ?";
                    self.session
                        .query_unpaged(del_query, (member.0, old_ts, conversation_id.0))
                        .await?;
                }
            }

            let insert_query = "INSERT INTO user_conversations (user_id, last_message_at, conversation_id) VALUES (?, ?, ?)";
            self.session
                .query_unpaged(insert_query, (member.0, now, conversation_id.0))
                .await?;
        }

        debug!(
            "Updated conversation {} metadata: last_sequence={}, {} members",
            conversation_id,
            sequence_num,
            members.len()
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

    /// Get messages after a given sequence number, returning decrypted envelope bytes.
    /// Used for delta sync — returns raw protobuf Envelope bytes ready for routing.
    pub async fn get_messages_after_sequence(
        &self,
        conversation_id: &ConversationId,
        last_sequence: i64,
        limit: i32,
    ) -> Result<Vec<Vec<u8>>> {
        // messages_by_conversation has DESC clustering order, but we want ASC for sync
        let query = "SELECT sequence_num, encrypted_content FROM messages_by_conversation WHERE conversation_id = ? AND sequence_num > ? ORDER BY sequence_num ASC LIMIT ?";
        let result = self
            .session
            .query_unpaged(query, (conversation_id.0, last_sequence, limit))
            .await?;

        let mut envelopes = Vec::new();
        if let Some(rows) = result.rows {
            for row in rows {
                let (_seq, encrypted): (i64, Option<Vec<u8>>) = row.into_typed()?;
                if let Some(data) = encrypted {
                    // Decrypt to get original Envelope bytes
                    match crypto::decrypt(&data, &self.encryption_key) {
                        Ok(decrypted) => envelopes.push(decrypted),
                        Err(e) => {
                            debug!(
                                "SYNC: failed to decrypt message in {}: {}",
                                conversation_id, e
                            );
                        }
                    }
                }
            }
        }

        Ok(envelopes)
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

    /// Get the encryption key (for re-encrypting edited content)
    pub fn encryption_key(&self) -> &[u8; 32] {
        &self.encryption_key
    }

    /// Get sequence number for a message by its message_id
    pub async fn get_sequence_by_message_id(
        &self,
        conversation_id: &ConversationId,
        message_id: &MessageId,
    ) -> Result<Option<i64>> {
        let query = "SELECT sequence_num FROM messages_by_conversation WHERE conversation_id = ? AND message_id = ? ALLOW FILTERING";
        let result = self
            .session
            .query_unpaged(query, (conversation_id.0, message_id.0))
            .await?;
        if let Some(rows) = result.rows {
            if let Some(row) = rows.into_iter().next() {
                let (seq,): (i64,) = row.into_typed()?;
                return Ok(Some(seq));
            }
        }
        Ok(None)
    }

    /// Get the sender of a message
    pub async fn get_message_sender(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
    ) -> Result<Option<UserId>> {
        let query = "SELECT sender_id FROM messages_by_conversation WHERE conversation_id = ? AND sequence_num = ?";
        let result = self
            .session
            .query_unpaged(query, (conversation_id.0, sequence_num))
            .await?;
        if let Some(rows) = result.rows {
            if let Some(row) = rows.into_iter().next() {
                let (sender_id,): (uuid::Uuid,) = row.into_typed()?;
                return Ok(Some(UserId(sender_id)));
            }
        }
        Ok(None)
    }

    /// Get the server timestamp of a message (as unix millis)
    pub async fn get_message_timestamp(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
    ) -> Result<Option<i64>> {
        let query = "SELECT server_timestamp FROM messages_by_conversation WHERE conversation_id = ? AND sequence_num = ?";
        let result = self
            .session
            .query_unpaged(query, (conversation_id.0, sequence_num))
            .await?;
        if let Some(rows) = result.rows {
            if let Some(row) = rows.into_iter().next() {
                let (ts,): (scylla::frame::value::CqlTimestamp,) = row.into_typed()?;
                return Ok(Some(ts.0));
            }
        }
        Ok(None)
    }

    /// Update message content (for edits). Reads current edit_version, increments, and writes back.
    pub async fn update_message_content(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
        encrypted_content: Vec<u8>,
    ) -> Result<()> {
        // Read current edit_version
        let read_query = "SELECT edit_version FROM messages_by_conversation WHERE conversation_id = ? AND sequence_num = ?";
        let result = self
            .session
            .query_unpaged(read_query, (conversation_id.0, sequence_num))
            .await?;
        let current_version: i32 = if let Some(rows) = result.rows {
            if let Some(row) = rows.into_iter().next() {
                let (v,): (Option<i32>,) = row.into_typed()?;
                v.unwrap_or(0)
            } else {
                0
            }
        } else {
            0
        };

        let new_version = current_version + 1;

        let update_query = "UPDATE messages_by_conversation SET encrypted_content = ?, edit_version = ? WHERE conversation_id = ? AND sequence_num = ?";
        self.session
            .query_unpaged(
                update_query,
                (
                    encrypted_content,
                    new_version,
                    conversation_id.0,
                    sequence_num,
                ),
            )
            .await?;

        debug!(
            "Updated message content in conversation {} seq {} (edit_version={})",
            conversation_id, sequence_num, new_version
        );
        Ok(())
    }

    /// Soft-delete a message (delete for everyone)
    pub async fn soft_delete_message(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
    ) -> Result<()> {
        let query = "UPDATE messages_by_conversation SET is_deleted = true WHERE conversation_id = ? AND sequence_num = ?";
        self.session
            .query_unpaged(query, (conversation_id.0, sequence_num))
            .await?;

        debug!(
            "Soft-deleted message in conversation {} seq {}",
            conversation_id, sequence_num
        );
        Ok(())
    }

    /// Delete a message for a specific user only
    pub async fn delete_message_for_user(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
        user_id: &UserId,
    ) -> Result<()> {
        let query = "UPDATE messages_by_conversation SET deleted_for = deleted_for + ? WHERE conversation_id = ? AND sequence_num = ?";
        let user_set: HashSet<uuid::Uuid> = HashSet::from([user_id.0]);
        self.session
            .query_unpaged(query, (user_set, conversation_id.0, sequence_num))
            .await?;

        debug!(
            "Deleted message for user {} in conversation {} seq {}",
            user_id, conversation_id, sequence_num
        );
        Ok(())
    }

    /// Add a reaction (emoji) from a user to a message.
    /// Uses read-modify-write since ScyllaDB map-of-frozen-sets requires full replacement.
    pub async fn add_reaction(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
        emoji: &str,
        user_id: &UserId,
    ) -> Result<()> {
        let mut reactions = self.read_reactions(conversation_id, sequence_num).await?;

        reactions
            .entry(emoji.to_string())
            .or_default()
            .insert(user_id.0);

        self.write_reactions(conversation_id, sequence_num, &reactions)
            .await?;

        debug!(
            "Added reaction '{}' from user {} on conversation {} seq {}",
            emoji, user_id, conversation_id, sequence_num
        );
        Ok(())
    }

    /// Remove a reaction (emoji) from a user on a message.
    /// Uses read-modify-write since ScyllaDB map-of-frozen-sets requires full replacement.
    pub async fn remove_reaction(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
        emoji: &str,
        user_id: &UserId,
    ) -> Result<()> {
        let mut reactions = self.read_reactions(conversation_id, sequence_num).await?;

        if let Some(users) = reactions.get_mut(emoji) {
            users.remove(&user_id.0);
            if users.is_empty() {
                reactions.remove(emoji);
            }
        }

        self.write_reactions(conversation_id, sequence_num, &reactions)
            .await?;

        debug!(
            "Removed reaction '{}' from user {} on conversation {} seq {}",
            emoji, user_id, conversation_id, sequence_num
        );
        Ok(())
    }

    /// Read the current reactions map for a message
    async fn read_reactions(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
    ) -> Result<HashMap<String, HashSet<uuid::Uuid>>> {
        let query = "SELECT reactions FROM messages_by_conversation WHERE conversation_id = ? AND sequence_num = ?";
        let result = self
            .session
            .query_unpaged(query, (conversation_id.0, sequence_num))
            .await?;

        if let Some(rows) = result.rows {
            if let Some(row) = rows.into_iter().next() {
                let (reactions,): (Option<HashMap<String, HashSet<uuid::Uuid>>>,) =
                    row.into_typed()?;
                return Ok(reactions.unwrap_or_default());
            }
        }
        Ok(HashMap::new())
    }

    /// Write the full reactions map for a message
    async fn write_reactions(
        &self,
        conversation_id: &ConversationId,
        sequence_num: i64,
        reactions: &HashMap<String, HashSet<uuid::Uuid>>,
    ) -> Result<()> {
        let query = "UPDATE messages_by_conversation SET reactions = ? WHERE conversation_id = ? AND sequence_num = ?";
        self.session
            .query_unpaged(query, (reactions, conversation_id.0, sequence_num))
            .await?;
        Ok(())
    }
}
