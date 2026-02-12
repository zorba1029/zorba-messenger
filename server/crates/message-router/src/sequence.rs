//! Sequence number management using Redis

use anyhow::Result;
use messenger_common::{redis_keys, ConversationId};
use redis::AsyncCommands;

/// Get next sequence number for a conversation (atomic increment)
pub async fn next_sequence(
    redis: &mut redis::aio::MultiplexedConnection,
    conv_id: &ConversationId,
) -> Result<i64> {
    let key = redis_keys::conversation_seq(conv_id);
    let seq: i64 = redis.incr(&key, 1).await?;
    Ok(seq)
}

/// Get current sequence number for a conversation (without incrementing)
#[allow(dead_code)]
pub async fn current_sequence(
    redis: &mut redis::aio::MultiplexedConnection,
    conv_id: &ConversationId,
) -> Result<i64> {
    let key = redis_keys::conversation_seq(conv_id);
    let seq: Option<i64> = redis.get(&key).await?;
    Ok(seq.unwrap_or(0))
}
