//! PostgreSQL database operations for users, devices, and refresh tokens

use crate::models::{Device, User};
use messenger_common::{AppError, UserId};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// Create a new user or return existing user by phone hash
pub async fn create_or_get_user(pool: &PgPool, phone_number: &str) -> Result<User, AppError> {
    let phone_hash = hash_phone(phone_number);

    // Try to find existing user
    let row = sqlx::query(
        "SELECT id, phone_hash, display_name, avatar_url, status_message, created_at, updated_at, last_seen_at 
         FROM users WHERE phone_hash = $1"
    )
    .bind(&phone_hash)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to query user: {}", e)))?;

    if let Some(row) = row {
        return Ok(User {
            id: UserId(row.get("id")),
            phone_hash: row.get("phone_hash"),
            display_name: row.get("display_name"),
            avatar_url: row.get("avatar_url"),
            status_message: row.get("status_message"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            last_seen_at: row.get("last_seen_at"),
        });
    }

    // Create new user
    let user_id = UserId::new();
    let row = sqlx::query(
        "INSERT INTO users (id, phone_hash, created_at, updated_at)
         VALUES ($1, $2, NOW(), NOW())
         RETURNING id, phone_hash, display_name, avatar_url, status_message, created_at, updated_at, last_seen_at"
    )
    .bind(user_id.0)
    .bind(&phone_hash)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to create user: {}", e)))?;

    Ok(User {
        id: UserId(row.get("id")),
        phone_hash: row.get("phone_hash"),
        display_name: row.get("display_name"),
        avatar_url: row.get("avatar_url"),
        status_message: row.get("status_message"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        last_seen_at: row.get("last_seen_at"),
    })
}

/// Create or update a device for a user
pub async fn upsert_device(
    pool: &PgPool,
    user_id: UserId,
    device_name: Option<String>,
    platform: Option<String>,
    push_token: Option<String>,
) -> Result<Device, AppError> {
    let device_id = Uuid::now_v7();

    let row = sqlx::query(
        "INSERT INTO devices (id, user_id, device_name, platform, push_token, created_at, last_active_at)
         VALUES ($1, $2, $3, $4, $5, NOW(), NOW())
         RETURNING id, user_id, device_name, platform, push_token, created_at, last_active_at"
    )
    .bind(device_id)
    .bind(user_id.0)
    .bind(device_name)
    .bind(platform)
    .bind(push_token)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to create device: {}", e)))?;

    Ok(Device {
        id: row.get("id"),
        user_id: UserId(row.get("user_id")),
        device_name: row.get("device_name"),
        platform: row.get("platform"),
        push_token: row.get("push_token"),
        created_at: row.get("created_at"),
        last_active_at: row.get("last_active_at"),
    })
}

/// Store refresh token in database
pub async fn store_refresh_token(
    pool: &PgPool,
    user_id: UserId,
    device_id: Uuid,
    token: &str,
    expires_at: chrono::DateTime<chrono::Utc>,
) -> Result<(), AppError> {
    let token_id = Uuid::now_v7();
    let token_hash = hash_token(token);

    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, device_id, token_hash, expires_at, created_at)
         VALUES ($1, $2, $3, $4, $5, NOW())",
    )
    .bind(token_id)
    .bind(user_id.0)
    .bind(device_id)
    .bind(&token_hash)
    .bind(expires_at)
    .execute(pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to store refresh token: {}", e)))?;

    Ok(())
}

/// Validate and consume refresh token (rotation)
pub async fn validate_and_rotate_refresh_token(
    pool: &PgPool,
    token: &str,
) -> Result<(UserId, Uuid), AppError> {
    let token_hash = hash_token(token);

    // Find and mark as revoked in a transaction
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Database(format!("failed to start transaction: {}", e)))?;

    let row = sqlx::query(
        "SELECT user_id, device_id, expires_at, revoked FROM refresh_tokens WHERE token_hash = $1",
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Database(format!("failed to query refresh token: {}", e)))?
    .ok_or_else(|| AppError::Unauthorized("invalid refresh token".to_string()))?;

    let revoked: bool = row.get("revoked");
    if revoked {
        return Err(AppError::Unauthorized("token already used".to_string()));
    }

    let expires_at: chrono::DateTime<chrono::Utc> = row.get("expires_at");
    if expires_at < chrono::Utc::now() {
        return Err(AppError::Unauthorized("token expired".to_string()));
    }

    // Mark as revoked
    sqlx::query("UPDATE refresh_tokens SET revoked = TRUE WHERE token_hash = $1")
        .bind(&token_hash)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(format!("failed to revoke token: {}", e)))?;

    tx.commit()
        .await
        .map_err(|e| AppError::Database(format!("failed to commit transaction: {}", e)))?;

    Ok((UserId(row.get("user_id")), row.get("device_id")))
}

/// Hash phone number with SHA-256
fn hash_phone(phone_number: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(phone_number.as_bytes());
    let result = hasher.finalize();
    format!("{:x}", result)
}

/// Hash token with SHA-256
fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    let result = hasher.finalize();
    format!("{:x}", result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_phone() {
        let phone = "+1234567890";
        let hash = hash_phone(phone);
        assert_eq!(hash.len(), 64); // SHA-256 = 64 hex chars
    }

    #[test]
    fn test_hash_token() {
        let token = "some-refresh-token";
        let hash = hash_token(token);
        assert_eq!(hash.len(), 64);
    }
}
