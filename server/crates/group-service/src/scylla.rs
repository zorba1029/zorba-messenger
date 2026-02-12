//! ScyllaDB operations for group conversations and membership

use crate::error::GroupError;
use messenger_common::{ConversationId, UserId};
use scylla::frame::value::CqlTimestamp;
use scylla::Session;

/// Create a conversation record in ScyllaDB
pub async fn create_conversation(
    session: &Session,
    conversation_id: ConversationId,
    conv_type: i8,
) -> Result<(), GroupError> {
    let query = r#"
        INSERT INTO conversations (conversation_id, type, created_at, last_message_at, last_sequence)
        VALUES (?, ?, currentTimestamp(), currentTimestamp(), 0)
    "#;

    session
        .query_unpaged(query, (conversation_id.0, conv_type))
        .await
        .map_err(|e| GroupError::Scylla(format!("failed to create conversation: {}", e)))?;

    Ok(())
}

/// Add a member to a conversation in ScyllaDB (conversation_members + user_conversations)
pub async fn add_conversation_member(
    session: &Session,
    conversation_id: ConversationId,
    user_id: UserId,
    role: i8,
) -> Result<(), GroupError> {
    // Insert into conversation_members
    let members_query = r#"
        INSERT INTO conversation_members (conversation_id, user_id, role, joined_at, last_read_seq)
        VALUES (?, ?, ?, currentTimestamp(), 0)
    "#;

    session
        .query_unpaged(members_query, (conversation_id.0, user_id.0, role))
        .await
        .map_err(|e| GroupError::Scylla(format!("failed to add conversation member: {}", e)))?;

    // Insert into user_conversations (reverse lookup)
    let user_conv_query = r#"
        INSERT INTO user_conversations (user_id, last_message_at, conversation_id)
        VALUES (?, currentTimestamp(), ?)
    "#;

    session
        .query_unpaged(user_conv_query, (user_id.0, conversation_id.0))
        .await
        .map_err(|e| GroupError::Scylla(format!("failed to add user_conversation: {}", e)))?;

    Ok(())
}

/// Remove a member from a conversation in ScyllaDB
///
/// NOTE: There is a known race condition when deleting from `user_conversations`.
/// The table's primary key is `(user_id, last_message_at, conversation_id)`, so we
/// must first query `last_message_at` and then delete using that value. If a new
/// message arrives between the query and delete, `last_message_at` will have changed
/// and the delete will miss the row, leaving an orphaned entry. This is acceptable
/// because: (1) the race window is extremely small, (2) member removal is infrequent,
/// and (3) an orphaned `user_conversations` row has no functional impact since the
/// `conversation_members` entry (the authoritative membership record) is deleted first.
pub async fn remove_conversation_member(
    session: &Session,
    conversation_id: ConversationId,
    user_id: UserId,
) -> Result<(), GroupError> {
    // Delete from conversation_members (authoritative membership record — do this first)
    let members_query =
        "DELETE FROM conversation_members WHERE conversation_id = ? AND user_id = ?";

    session
        .query_unpaged(members_query, (conversation_id.0, user_id.0))
        .await
        .map_err(|e| GroupError::Scylla(format!("failed to remove conversation member: {}", e)))?;

    // For user_conversations, we need last_message_at to form the full primary key.
    // Query it first, then delete. See race condition note above.
    let lookup_query = r#"
        SELECT last_message_at FROM user_conversations
        WHERE user_id = ? AND conversation_id = ?
        ALLOW FILTERING
    "#;

    let result = session
        .query_unpaged(lookup_query, (user_id.0, conversation_id.0))
        .await
        .map_err(|e| GroupError::Scylla(format!("failed to lookup user_conversation: {}", e)))?;

    if let Some(rows) = result.rows {
        for row in rows {
            let (last_message_at,): (CqlTimestamp,) = row.into_typed().map_err(|e| {
                GroupError::Scylla(format!("failed to parse user_conversation row: {}", e))
            })?;

            let delete_query = r#"
                DELETE FROM user_conversations
                WHERE user_id = ? AND last_message_at = ? AND conversation_id = ?
            "#;

            session
                .query_unpaged(
                    delete_query,
                    (user_id.0, last_message_at, conversation_id.0),
                )
                .await
                .map_err(|e| {
                    GroupError::Scylla(format!("failed to delete user_conversation: {}", e))
                })?;
        }
    }

    Ok(())
}

/// Update a member's role in conversation_members
pub async fn update_member_role(
    session: &Session,
    conversation_id: ConversationId,
    user_id: UserId,
    role: i8,
) -> Result<(), GroupError> {
    let query =
        "UPDATE conversation_members SET role = ? WHERE conversation_id = ? AND user_id = ?";

    session
        .query_unpaged(query, (role, conversation_id.0, user_id.0))
        .await
        .map_err(|e| GroupError::Scylla(format!("failed to update member role: {}", e)))?;

    Ok(())
}
