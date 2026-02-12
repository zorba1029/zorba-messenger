//! OTP (One-Time Password) generation and validation

use messenger_common::{redis_keys, AppError};
use rand::Rng;
use redis::AsyncCommands;
use sha2::{Digest, Sha256};

const OTP_TTL_SECONDS: u64 = 300; // 5 minutes
const OTP_RATE_LIMIT_WINDOW: i64 = 3600; // 1 hour
const OTP_RATE_LIMIT_MAX: i32 = 5; // Max 5 OTP per hour per phone

/// Generate a 6-digit OTP code
pub fn generate_otp() -> String {
    let mut rng = rand::thread_rng();
    let code: u32 = rng.gen_range(0..1_000_000);
    format!("{:06}", code)
}

/// Hash phone number for privacy
pub fn hash_phone(phone_number: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(phone_number.as_bytes());
    let result = hasher.finalize();
    format!("{:x}", result)
}

/// Store OTP in Redis with TTL and rate limiting
pub async fn store_otp(
    redis: &mut redis::aio::ConnectionManager,
    phone_number: &str,
    otp_code: &str,
) -> Result<(), AppError> {
    let phone_hash = hash_phone(phone_number);

    // Check rate limit
    let rate_limit_key = redis_keys::otp_rate_limit(&phone_hash);
    let count: i32 = redis.get(&rate_limit_key).await.unwrap_or(0);

    if count >= OTP_RATE_LIMIT_MAX {
        return Err(AppError::Validation(
            "too many OTP requests, please try again later".to_string(),
        ));
    }

    // Store OTP
    let otp_key = redis_keys::otp(&phone_hash);
    let _: () = redis
        .set_ex(&otp_key, otp_code, OTP_TTL_SECONDS)
        .await
        .map_err(|e| AppError::Redis(format!("failed to store OTP: {}", e)))?;

    // Increment rate limit counter
    let _: () = redis
        .incr(&rate_limit_key, 1)
        .await
        .map_err(|e| AppError::Redis(format!("failed to increment rate limit: {}", e)))?;

    // Set TTL on rate limit key if it's new
    if count == 0 {
        let _: () = redis
            .expire(&rate_limit_key, OTP_RATE_LIMIT_WINDOW)
            .await
            .map_err(|e| AppError::Redis(format!("failed to set rate limit TTL: {}", e)))?;
    }

    Ok(())
}

/// Validate OTP from Redis
pub async fn validate_otp(
    redis: &mut redis::aio::ConnectionManager,
    phone_number: &str,
    otp_code: &str,
) -> Result<bool, AppError> {
    let phone_hash = hash_phone(phone_number);
    let otp_key = redis_keys::otp(&phone_hash);

    let stored_otp: Option<String> = redis
        .get(&otp_key)
        .await
        .map_err(|e| AppError::Redis(format!("failed to get OTP: {}", e)))?;

    match stored_otp {
        Some(stored)
            if stored.len() == otp_code.len() && {
                use subtle::ConstantTimeEq;
                stored.as_bytes().ct_eq(otp_code.as_bytes()).into()
            } =>
        {
            // OTP is valid, delete it (single use)
            let _: () = redis
                .del(&otp_key)
                .await
                .map_err(|e| AppError::Redis(format!("failed to delete OTP: {}", e)))?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Check if OTP should be mocked (dev mode)
pub fn is_dev_mode() -> bool {
    std::env::var("APP_ENV").unwrap_or_else(|_| "local".to_string()) == "local"
}

/// Get dev mode OTP (always "123456")
pub fn dev_otp() -> String {
    "123456".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTP_LENGTH: usize = 6;

    #[test]
    fn test_generate_otp() {
        let otp = generate_otp();
        assert_eq!(otp.len(), OTP_LENGTH);
        assert!(otp.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn test_hash_phone() {
        let phone = "+1234567890";
        let hash1 = hash_phone(phone);
        let hash2 = hash_phone(phone);

        // Same input produces same hash
        assert_eq!(hash1, hash2);

        // Hash is hex string
        assert_eq!(hash1.len(), 64); // SHA-256 produces 64 hex chars

        // Different input produces different hash
        let hash3 = hash_phone("+9876543210");
        assert_ne!(hash1, hash3);
    }

    #[test]
    fn test_dev_otp() {
        let otp = dev_otp();
        assert_eq!(otp, "123456");
        assert_eq!(otp.len(), OTP_LENGTH);
    }
}
