//! PostgreSQL database operations for users, devices, and refresh tokens

use crate::models::{Device, User};
use messenger_common::{AppError, UserId};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// Result of creating or getting a user, includes registration status
pub struct CreateOrGetUserResult {
    pub user: User,
    pub registration_complete: bool,
}

/// Create a new user or return existing user by phone hash
pub async fn create_or_get_user(
    pool: &PgPool,
    phone_number: &str,
) -> Result<CreateOrGetUserResult, AppError> {
    let phone_hash = hash_phone(phone_number);
    let phone_masked = mask_phone(phone_number);

    // Try to find existing user
    let row = sqlx::query(
        "SELECT id, phone_hash, display_name, avatar_url, status_message, created_at, updated_at, last_seen_at, registration_complete
         FROM users WHERE phone_hash = $1",
    )
    .bind(&phone_hash)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to query user: {}", e)))?;

    if let Some(row) = row {
        let registration_complete: bool = row.get("registration_complete");
        return Ok(CreateOrGetUserResult {
            user: User {
                id: UserId(row.get("id")),
                phone_hash: row.get("phone_hash"),
                display_name: row.get("display_name"),
                avatar_url: row.get("avatar_url"),
                status_message: row.get("status_message"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
                last_seen_at: row.get("last_seen_at"),
            },
            registration_complete,
        });
    }

    // Create new user
    let user_id = UserId::new();
    let row = sqlx::query(
        "INSERT INTO users (id, phone_hash, phone_masked, created_at, updated_at)
         VALUES ($1, $2, $3, NOW(), NOW())
         RETURNING id, phone_hash, display_name, avatar_url, status_message, created_at, updated_at, last_seen_at, registration_complete",
    )
    .bind(user_id.0)
    .bind(&phone_hash)
    .bind(&phone_masked)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to create user: {}", e)))?;

    let registration_complete: bool = row.get("registration_complete");
    Ok(CreateOrGetUserResult {
        user: User {
            id: UserId(row.get("id")),
            phone_hash: row.get("phone_hash"),
            display_name: row.get("display_name"),
            avatar_url: row.get("avatar_url"),
            status_message: row.get("status_message"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            last_seen_at: row.get("last_seen_at"),
        },
        registration_complete,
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

/// Hash an email address with SHA-256 (normalized: lowercase + trimmed)
pub fn hash_email(email: &str) -> String {
    let normalized = email.trim().to_lowercase();
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    let result = hasher.finalize();
    format!("{:x}", result)
}

/// Complete registration: set nickname, password hash, and optionally email hash + display name
pub async fn complete_registration(
    pool: &PgPool,
    user_id: UserId,
    nickname: &str,
    password_hash: &str,
    email_hash: Option<&str>,
    display_name: Option<&str>,
    email_masked: Option<&str>,
) -> Result<(), AppError> {
    let effective_display_name = display_name.unwrap_or(nickname);

    let result = sqlx::query(
        "UPDATE users SET
            nickname = $2,
            password_hash = $3,
            email_hash = $4,
            display_name = $5,
            email_masked = $6,
            registration_complete = TRUE,
            updated_at = NOW()
         WHERE id = $1 AND registration_complete = FALSE",
    )
    .bind(user_id.0)
    .bind(nickname)
    .bind(password_hash)
    .bind(email_hash)
    .bind(effective_display_name)
    .bind(email_masked)
    .execute(pool)
    .await;

    match result {
        Ok(r) => {
            if r.rows_affected() == 0 {
                return Err(AppError::Conflict(
                    "registration already completed".to_string(),
                ));
            }
            Ok(())
        }
        Err(e) => {
            let err_str = e.to_string();
            if err_str.contains("idx_users_nickname") || err_str.contains("users_nickname_key") {
                return Err(AppError::Conflict("nickname already taken".to_string()));
            }
            if err_str.contains("idx_users_email_hash") || err_str.contains("users_email_hash_key")
            {
                return Err(AppError::Conflict("email already registered".to_string()));
            }
            Err(AppError::Database(format!(
                "failed to complete registration: {}",
                e
            )))
        }
    }
}

/// Find a user by email hash (for email login)
pub async fn find_user_by_email_hash(
    pool: &PgPool,
    email_hash: &str,
) -> Result<Option<User>, AppError> {
    let row = sqlx::query(
        "SELECT id, phone_hash, display_name, avatar_url, status_message, created_at, updated_at, last_seen_at
         FROM users WHERE email_hash = $1 AND registration_complete = TRUE",
    )
    .bind(email_hash)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to query user by email: {}", e)))?;

    Ok(row.map(|r| User {
        id: UserId(r.get("id")),
        phone_hash: r.get("phone_hash"),
        display_name: r.get("display_name"),
        avatar_url: r.get("avatar_url"),
        status_message: r.get("status_message"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
        last_seen_at: r.get("last_seen_at"),
    }))
}

/// Find a user by nickname (for nickname login)
pub async fn find_user_by_nickname(
    pool: &PgPool,
    nickname: &str,
) -> Result<Option<User>, AppError> {
    let row = sqlx::query(
        "SELECT id, phone_hash, display_name, avatar_url, status_message, created_at, updated_at, last_seen_at
         FROM users WHERE nickname = $1 AND registration_complete = TRUE",
    )
    .bind(nickname)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Database(format!("failed to query user by nickname: {}", e)))?;

    Ok(row.map(|r| User {
        id: UserId(r.get("id")),
        phone_hash: r.get("phone_hash"),
        display_name: r.get("display_name"),
        avatar_url: r.get("avatar_url"),
        status_message: r.get("status_message"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
        last_seen_at: r.get("last_seen_at"),
    }))
}

/// Get password hash for a user (for login verification)
pub async fn get_password_hash(pool: &PgPool, user_id: UserId) -> Result<Option<String>, AppError> {
    let row = sqlx::query("SELECT password_hash FROM users WHERE id = $1")
        .bind(user_id.0)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::Database(format!("failed to get password hash: {}", e)))?;

    Ok(row.and_then(|r| r.get("password_hash")))
}

/// Check if a nickname is available
pub async fn is_nickname_available(pool: &PgPool, nickname: &str) -> Result<bool, AppError> {
    let row = sqlx::query("SELECT 1 FROM users WHERE nickname = $1")
        .bind(nickname)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::Database(format!("failed to check nickname: {}", e)))?;

    Ok(row.is_none())
}

/// Mask a phone number for display: +1234567890 → +1***7890
pub fn mask_phone(phone: &str) -> String {
    let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() <= 4 {
        return phone.to_string();
    }
    let prefix = if phone.starts_with('+') { "+" } else { "" };
    let first = &digits[..1];
    let last4 = &digits[digits.len() - 4..];
    format!("{}{}***{}", prefix, first, last4)
}

/// Mask an email for display: test@example.com → t***@example.com
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            if local.is_empty() {
                return format!("***@{}", domain);
            }
            let first = &local[..1];
            format!("{}***@{}", first, domain)
        }
        None => "***".to_string(),
    }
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

    #[test]
    fn test_hash_email_normalization() {
        let hash1 = hash_email("Alice@Example.com");
        let hash2 = hash_email("alice@example.com");
        let hash3 = hash_email("  alice@example.com  ");
        assert_eq!(hash1, hash2);
        assert_eq!(hash2, hash3);
    }

    #[test]
    fn test_hash_email_length() {
        let hash = hash_email("test@example.com");
        assert_eq!(hash.len(), 64); // SHA-256 = 64 hex chars
    }

    #[test]
    fn test_mask_phone() {
        assert_eq!(mask_phone("+1234567890"), "+1***7890");
        assert_eq!(mask_phone("+821012345678"), "+8***5678");
        assert_eq!(mask_phone("+1234"), "+1234"); // too short to mask
    }

    #[test]
    fn test_mask_email() {
        assert_eq!(mask_email("test@example.com"), "t***@example.com");
        assert_eq!(mask_email("alice.smith@gmail.com"), "a***@gmail.com");
        assert_eq!(mask_email("x@y.com"), "x***@y.com");
    }
}
