//! Typing indicator management with rate limiting

use anyhow::Result;
use messenger_common::{time::now_ms, ConversationId, UserId};
use redis::{aio::MultiplexedConnection, AsyncCommands};
use std::sync::Arc;

/// Typing indicator data
#[derive(Debug, Clone)]
pub struct TypingIndicator {
    pub conversation_id: ConversationId,
    pub user_id: UserId,
    pub is_typing: bool,
}

const TYPING_TTL: u64 = 5; // 5 seconds
const TYPING_RATE_LIMIT_MS: i64 = 1000; // 1 second

/// Start typing indicator
pub async fn start_typing(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    conversation_id: ConversationId,
    user_id: UserId,
) -> Result<()> {
    let mut conn = redis.lock().await;

    // Check rate limit
    if !check_rate_limit(&mut conn, conversation_id, user_id).await? {
        // Rate limited - silently ignore
        return Ok(());
    }

    // Set typing indicator with TTL
    let typing_key = format!("typing:{}:{}", conversation_id, user_id);
    let _: () = conn.set_ex(&typing_key, "1", TYPING_TTL).await?;

    // Update last typing timestamp for rate limiting
    let rate_limit_key = format!("typing_rate:{}:{}", conversation_id, user_id);
    let _: () = conn.set_ex(&rate_limit_key, now_ms(), 1).await?;

    Ok(())
}

/// Stop typing indicator
pub async fn stop_typing(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    conversation_id: ConversationId,
    user_id: UserId,
) -> Result<()> {
    let mut conn = redis.lock().await;

    let typing_key = format!("typing:{}:{}", conversation_id, user_id);
    let _: () = conn.del(&typing_key).await?;

    Ok(())
}

/// Check if user is typing
pub async fn is_typing(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    conversation_id: ConversationId,
    user_id: UserId,
) -> Result<bool> {
    let mut conn = redis.lock().await;

    let typing_key = format!("typing:{}:{}", conversation_id, user_id);
    let exists: bool = conn.exists(&typing_key).await?;

    Ok(exists)
}

/// Get all users typing in a conversation
pub async fn get_typing_users(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    conversation_id: ConversationId,
) -> Result<Vec<UserId>> {
    let mut conn = redis.lock().await;

    // Scan for typing:{conversation_id}:* keys
    let pattern = format!("typing:{}:*", conversation_id);
    let keys: Vec<String> = conn.keys(&pattern).await?;

    let mut user_ids = Vec::new();
    for key in keys {
        // Extract user_id from typing:{conv_id}:{user_id}
        if let Some(user_id_str) = key.split(':').nth(2) {
            if let Ok(user_id) = user_id_str.parse::<UserId>() {
                user_ids.push(user_id);
            }
        }
    }

    Ok(user_ids)
}

/// Check rate limit (max 1 typing event per second per user per conversation)
async fn check_rate_limit(
    conn: &mut MultiplexedConnection,
    conversation_id: ConversationId,
    user_id: UserId,
) -> Result<bool> {
    let rate_limit_key = format!("typing_rate:{}:{}", conversation_id, user_id);

    let last_typing: Option<i64> = conn.get(&rate_limit_key).await?;

    if let Some(last) = last_typing {
        let elapsed = now_ms() - last;
        Ok(elapsed >= TYPING_RATE_LIMIT_MS)
    } else {
        Ok(true)
    }
}
