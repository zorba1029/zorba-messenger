//! PostgreSQL operations for device management

use crate::models::DeviceInfo;
use messenger_common::UserId;
use sqlx::{PgPool, Row};

/// Get all devices for a user
pub async fn get_user_devices(pool: &PgPool, user_id: UserId) -> anyhow::Result<Vec<DeviceInfo>> {
    let rows = sqlx::query(
        "SELECT id, user_id, device_name, platform, push_token, created_at, last_active_at
         FROM devices WHERE user_id = $1
         ORDER BY created_at DESC",
    )
    .bind(user_id.0)
    .fetch_all(pool)
    .await?;

    Ok(rows.iter().map(row_to_device).collect())
}

/// Register a new device for a user
pub async fn register_device(
    pool: &PgPool,
    user_id: UserId,
    device_name: Option<&str>,
    platform: &str,
    push_token: Option<&str>,
) -> anyhow::Result<DeviceInfo> {
    let id = uuid::Uuid::now_v7();
    let row = sqlx::query(
        "INSERT INTO devices (id, user_id, device_name, platform, push_token, created_at, last_active_at)
         VALUES ($1, $2, $3, $4, $5, NOW(), NOW())
         RETURNING id, user_id, device_name, platform, push_token, created_at, last_active_at",
    )
    .bind(id)
    .bind(user_id.0)
    .bind(device_name)
    .bind(platform)
    .bind(push_token)
    .fetch_one(pool)
    .await?;

    Ok(row_to_device(&row))
}

/// Update a device's push token
pub async fn update_push_token(
    pool: &PgPool,
    device_id: uuid::Uuid,
    push_token: &str,
) -> anyhow::Result<()> {
    sqlx::query("UPDATE devices SET push_token = $2 WHERE id = $1")
        .bind(device_id)
        .bind(push_token)
        .execute(pool)
        .await?;

    Ok(())
}

/// Remove a device (validates user ownership)
pub async fn remove_device(
    pool: &PgPool,
    device_id: uuid::Uuid,
    user_id: UserId,
) -> anyhow::Result<()> {
    let result = sqlx::query("DELETE FROM devices WHERE id = $1 AND user_id = $2")
        .bind(device_id)
        .bind(user_id.0)
        .execute(pool)
        .await?;

    if result.rows_affected() == 0 {
        anyhow::bail!("device not found or not owned by user");
    }

    Ok(())
}

/// List all devices for a user
pub async fn list_devices(pool: &PgPool, user_id: UserId) -> anyhow::Result<Vec<DeviceInfo>> {
    get_user_devices(pool, user_id).await
}

fn row_to_device(row: &sqlx::postgres::PgRow) -> DeviceInfo {
    DeviceInfo {
        id: row.get("id"),
        user_id: UserId(row.get("user_id")),
        device_name: row.get("device_name"),
        platform: row.get("platform"),
        push_token: row.get("push_token"),
        created_at: row.get("created_at"),
        last_active_at: row.get("last_active_at"),
    }
}
