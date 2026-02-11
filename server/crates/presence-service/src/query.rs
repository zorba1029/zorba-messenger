//! Batch presence queries for contact lists

use anyhow::Result;
use messenger_common::UserId;
use redis::{aio::MultiplexedConnection, AsyncCommands};
use std::sync::Arc;

use crate::presence::PresenceStatus;

/// Get presence for multiple users (batch)
pub async fn get_presence_batch(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    user_ids: &[UserId],
) -> Result<Vec<(UserId, Option<PresenceStatus>)>> {
    let mut conn = redis.lock().await;

    let mut results = Vec::with_capacity(user_ids.len());

    // Build keys for MGET
    let presence_keys: Vec<String> = user_ids
        .iter()
        .map(|id| format!("presence:{}", id))
        .collect();

    // Use pipeline to get all presence hashes efficiently
    for (idx, user_id) in user_ids.iter().enumerate() {
        let presence_key = &presence_keys[idx];

        // Get presence hash fields
        let result: Vec<Option<String>> = conn
            .hget(
                presence_key,
                &["status", "server_id", "last_seen", "device_id"],
            )
            .await?;

        let presence = if let Some(status) = &result[0] {
            let last_seen = result[2]
                .as_ref()
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);

            Some(PresenceStatus {
                status: status.clone(),
                server_id: result[1].clone(),
                last_seen,
                device_id: result[3].clone(),
            })
        } else {
            // User is offline, check last_seen
            let last_seen_key = format!("last_seen:{}", user_id);
            let last_seen: Option<i64> = conn.get(&last_seen_key).await?;

            Some(PresenceStatus {
                status: "offline".to_string(),
                server_id: None,
                last_seen: last_seen.unwrap_or(0),
                device_id: None,
            })
        };

        results.push((*user_id, presence));
    }

    Ok(results)
}
