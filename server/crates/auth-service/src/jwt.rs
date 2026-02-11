//! JWT token creation and validation using EdDSA (Ed25519)

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier};
use messenger_common::{AppError, UserId};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// JWT claims structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Subject - user ID
    pub sub: String,
    /// Issued at - Unix timestamp in seconds
    pub iat: i64,
    /// Expiration - Unix timestamp in seconds
    pub exp: i64,
    /// Device ID
    pub device_id: String,
}

/// JWT header
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Header {
    alg: String,
    typ: String,
}

impl Default for Header {
    fn default() -> Self {
        Self {
            alg: "EdDSA".to_string(),
            typ: "JWT".to_string(),
        }
    }
}

/// Create access token
pub fn create_access_token(
    user_id: UserId,
    device_id: Uuid,
    secret: &str,
    ttl_seconds: i64,
) -> Result<String, AppError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("time error: {}", e)))?
        .as_secs() as i64;

    let claims = Claims {
        sub: user_id.to_string(),
        iat: now,
        exp: now + ttl_seconds,
        device_id: device_id.to_string(),
    };

    create_token(&claims, secret)
}

/// Create refresh token
pub fn create_refresh_token(
    user_id: UserId,
    device_id: Uuid,
    secret: &str,
    ttl_seconds: i64,
) -> Result<String, AppError> {
    create_access_token(user_id, device_id, secret, ttl_seconds)
}

/// Validate and decode JWT token
pub fn validate_token(token: &str, secret: &str) -> Result<Claims, AppError> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err(AppError::Unauthorized("invalid token format".to_string()));
    }

    let _header_json = base64_url_decode(parts[0])?;
    let payload_json = base64_url_decode(parts[1])?;
    let signature_bytes = base64_url_decode(parts[2])?;

    // Verify signature
    let signing_message = format!("{}.{}", parts[0], parts[1]);
    verify_signature(&signing_message, &signature_bytes, secret)?;

    // Parse claims
    let claims: Claims = serde_json::from_slice(&payload_json)
        .map_err(|e| AppError::Unauthorized(format!("invalid claims: {}", e)))?;

    // Check expiration
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("time error: {}", e)))?
        .as_secs() as i64;

    if claims.exp < now {
        return Err(AppError::Unauthorized("token expired".to_string()));
    }

    Ok(claims)
}

/// Create a signed JWT token
fn create_token(claims: &Claims, secret: &str) -> Result<String, AppError> {
    let header = Header::default();

    let header_json = serde_json::to_vec(&header)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("header serialization: {}", e)))?;
    let payload_json = serde_json::to_vec(claims)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("payload serialization: {}", e)))?;

    let header_b64 = base64_url_encode(&header_json);
    let payload_b64 = base64_url_encode(&payload_json);

    let signing_message = format!("{}.{}", header_b64, payload_b64);
    let signature = sign_message(&signing_message, secret)?;
    let signature_b64 = base64_url_encode(&signature);

    Ok(format!("{}.{}.{}", header_b64, payload_b64, signature_b64))
}

/// Sign message with Ed25519
fn sign_message(message: &str, secret: &str) -> Result<Vec<u8>, AppError> {
    // Derive signing key from secret (in production, use proper key derivation)
    let mut key_bytes = [0u8; 32];
    let secret_bytes = secret.as_bytes();
    let len = secret_bytes.len().min(32);
    key_bytes[..len].copy_from_slice(&secret_bytes[..len]);

    let signing_key = SigningKey::from_bytes(&key_bytes);
    let signature = signing_key.sign(message.as_bytes());

    Ok(signature.to_bytes().to_vec())
}

/// Verify Ed25519 signature
fn verify_signature(message: &str, signature_bytes: &[u8], secret: &str) -> Result<(), AppError> {
    // Derive verifying key from secret (same as signing)
    let mut key_bytes = [0u8; 32];
    let secret_bytes = secret.as_bytes();
    let len = secret_bytes.len().min(32);
    key_bytes[..len].copy_from_slice(&secret_bytes[..len]);

    let signing_key = SigningKey::from_bytes(&key_bytes);
    let verifying_key = signing_key.verifying_key();

    if signature_bytes.len() != 64 {
        return Err(AppError::Unauthorized(
            "invalid signature length".to_string(),
        ));
    }

    let mut sig_array = [0u8; 64];
    sig_array.copy_from_slice(signature_bytes);
    let signature = Signature::from_bytes(&sig_array);

    verifying_key
        .verify(message.as_bytes(), &signature)
        .map_err(|_| AppError::Unauthorized("signature verification failed".to_string()))?;

    Ok(())
}

/// Base64 URL-safe encoding (no padding)
fn base64_url_encode(data: &[u8]) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    URL_SAFE_NO_PAD.encode(data)
}

/// Base64 URL-safe decoding
fn base64_url_decode(data: &str) -> Result<Vec<u8>, AppError> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    URL_SAFE_NO_PAD
        .decode(data)
        .map_err(|e| AppError::Unauthorized(format!("base64 decode error: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_and_validate_token() {
        let user_id = UserId::new();
        let device_id = Uuid::now_v7();
        let secret = "test-secret-key-for-testing-purposes";

        let token =
            create_access_token(user_id, device_id, secret, 3600).expect("Failed to create token");

        assert!(!token.is_empty());
        assert_eq!(token.matches('.').count(), 2); // JWT has 3 parts

        let claims = validate_token(&token, secret).expect("Failed to validate token");
        assert_eq!(claims.sub, user_id.to_string());
        assert_eq!(claims.device_id, device_id.to_string());
    }

    #[test]
    fn test_expired_token() {
        let user_id = UserId::new();
        let device_id = Uuid::now_v7();
        let secret = "test-secret";

        // Create token with -1 second TTL (already expired)
        let token =
            create_access_token(user_id, device_id, secret, -1).expect("Failed to create token");

        let result = validate_token(&token, secret);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), AppError::Unauthorized(_)));
    }

    #[test]
    fn test_invalid_signature() {
        let user_id = UserId::new();
        let device_id = Uuid::now_v7();
        let secret = "test-secret";

        let token =
            create_access_token(user_id, device_id, secret, 3600).expect("Failed to create token");

        // Try to validate with different secret
        let result = validate_token(&token, "wrong-secret");
        assert!(result.is_err());
    }

    #[test]
    fn test_malformed_token() {
        let result = validate_token("not.a.valid.jwt.token", "secret");
        assert!(result.is_err());

        let result = validate_token("only-one-part", "secret");
        assert!(result.is_err());
    }
}
