//! Presence tracking (online/offline status)

use anyhow::Result;
use messenger_common::{redis_keys, time::now_ms, UserId};
use redis::{aio::MultiplexedConnection, AsyncCommands};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// User presence status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresenceStatus {
    pub status: String, // "online" | "offline"
    pub server_id: Option<String>,
    pub last_seen: i64, // unix ms
    pub device_id: Option<String>,
}

const PRESENCE_TTL_I64: i64 = 300; // 5 minutes (for expire)
const PRESENCE_TTL_U64: u64 = 300; // 5 minutes (for set_ex)

/// Set user as online
pub async fn set_online(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    user_id: UserId,
    server_id: &str,
    device_id: &str,
) -> Result<()> {
    let mut conn = redis.lock().await;

    // Set presence hash
    let presence_key = redis_keys::presence(&user_id);
    let timestamp = now_ms();

    let _: () = redis::pipe()
        .atomic()
        .hset(&presence_key, "status", "online")
        .ignore()
        .hset(&presence_key, "server_id", server_id)
        .ignore()
        .hset(&presence_key, "last_seen", timestamp)
        .ignore()
        .hset(&presence_key, "device_id", device_id)
        .ignore()
        .expire(&presence_key, PRESENCE_TTL_I64)
        .ignore()
        .query_async(&mut *conn)
        .await?;

    // Set user_server mapping for routing
    let user_server_key = redis_keys::user_server(&user_id);
    let _: () = conn
        .set_ex(&user_server_key, server_id, PRESENCE_TTL_U64)
        .await?;

    // Publish presence update for fan-out
    let update_msg = format!("{}:online:{}", user_id, timestamp);
    let _: () = redis::cmd("PUBLISH")
        .arg("presence:updates")
        .arg(&update_msg)
        .query_async(&mut *conn)
        .await?;

    Ok(())
}

/// Set user as offline
pub async fn set_offline(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    user_id: UserId,
) -> Result<()> {
    let mut conn = redis.lock().await;

    let presence_key = redis_keys::presence(&user_id);
    let user_server_key = redis_keys::user_server(&user_id);
    let last_seen_key = redis_keys::last_seen(&user_id);
    let timestamp = now_ms();

    // Delete presence and user_server
    let _: () = conn.del(&presence_key).await?;
    let _: () = conn.del(&user_server_key).await?;

    // Set last_seen
    let _: () = conn.set(last_seen_key, timestamp).await?;

    // Publish presence update for fan-out
    let update_msg = format!("{}:offline:{}", user_id, timestamp);
    let _: () = redis::cmd("PUBLISH")
        .arg("presence:updates")
        .arg(&update_msg)
        .query_async(&mut *conn)
        .await?;

    Ok(())
}

/// Refresh presence TTL (called by heartbeat)
pub async fn refresh_presence(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    user_id: UserId,
) -> Result<()> {
    let mut conn = redis.lock().await;

    let presence_key = redis_keys::presence(&user_id);
    let user_server_key = redis_keys::user_server(&user_id);

    // Update last_seen and refresh TTL
    let timestamp = now_ms();

    let _: () = redis::pipe()
        .atomic()
        .hset(&presence_key, "last_seen", timestamp)
        .ignore()
        .expire(&presence_key, PRESENCE_TTL_I64)
        .ignore()
        .expire(&user_server_key, PRESENCE_TTL_I64)
        .ignore()
        .query_async(&mut *conn)
        .await?;

    Ok(())
}

/// Get presence for a user
pub async fn get_presence(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    user_id: UserId,
) -> Result<Option<PresenceStatus>> {
    let mut conn = redis.lock().await;

    let presence_key = redis_keys::presence(&user_id);

    // Try to get presence hash
    let result: Vec<Option<String>> = conn
        .hget(
            &presence_key,
            &["status", "server_id", "last_seen", "device_id"],
        )
        .await?;

    if let Some(status) = &result[0] {
        let last_seen = result[2]
            .as_ref()
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);

        Ok(Some(PresenceStatus {
            status: status.clone(),
            server_id: result[1].clone(),
            last_seen,
            device_id: result[3].clone(),
        }))
    } else {
        // User is offline, check last_seen
        let last_seen_key = redis_keys::last_seen(&user_id);
        let last_seen: Option<i64> = conn.get(&last_seen_key).await?;

        Ok(Some(PresenceStatus {
            status: "offline".to_string(),
            server_id: None,
            last_seen: last_seen.unwrap_or(0),
            device_id: None,
        }))
    }
}

/// Get server ID for a user (for message routing)
pub async fn get_user_server(
    redis: &Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    user_id: UserId,
) -> Result<Option<String>> {
    let mut conn = redis.lock().await;

    let user_server_key = redis_keys::user_server(&user_id);
    let server_id: Option<String> = conn.get(&user_server_key).await?;

    Ok(server_id)
}
