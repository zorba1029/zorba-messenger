//! Password hashing (Argon2id) and validation utilities

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use messenger_common::AppError;

/// Hash a password with Argon2id (OWASP 2024: m=19456, t=2, p=1)
pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    let params = Params::new(19456, 2, 1, None)
        .map_err(|e| AppError::Validation(format!("argon2 params error: {}", e)))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AppError::Validation(format!("password hash error: {}", e)))?;
    Ok(hash.to_string())
}

/// Verify a password against an Argon2id hash
pub fn verify_password(password: &str, hash: &str) -> Result<bool, AppError> {
    let parsed = PasswordHash::new(hash)
        .map_err(|e| AppError::Validation(format!("invalid password hash: {}", e)))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

/// Perform a dummy Argon2id hash to prevent timing-based user enumeration
pub fn dummy_verify() {
    let dummy_hash = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHQ$dummyhashvalue";
    let _ = PasswordHash::new(dummy_hash)
        .ok()
        .and_then(|h| Argon2::default().verify_password(b"dummy", &h).ok());
}

/// Validate password strength: 8-128 characters
pub fn validate_password(password: &str) -> Result<(), AppError> {
    if password.len() < 8 {
        return Err(AppError::Validation(
            "password must be at least 8 characters".to_string(),
        ));
    }
    if password.len() > 128 {
        return Err(AppError::Validation(
            "password must be at most 128 characters".to_string(),
        ));
    }
    Ok(())
}

/// Validate nickname: 3-30 chars, lowercase alphanumeric + underscore, no leading/trailing underscore
pub fn validate_nickname(nickname: &str) -> Result<(), AppError> {
    if nickname.len() < 3 {
        return Err(AppError::Validation(
            "nickname must be at least 3 characters".to_string(),
        ));
    }
    if nickname.len() > 30 {
        return Err(AppError::Validation(
            "nickname must be at most 30 characters".to_string(),
        ));
    }
    if nickname.starts_with('_') || nickname.ends_with('_') {
        return Err(AppError::Validation(
            "nickname cannot start or end with underscore".to_string(),
        ));
    }
    if !nickname
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(AppError::Validation(
            "nickname must contain only lowercase letters, digits, and underscores".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_and_verify_password() {
        let password = "mysecurepassword123";
        let hash = hash_password(password).expect("hash should succeed");

        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password(password, &hash).expect("verify should succeed"));
        assert!(!verify_password("wrongpassword", &hash).expect("verify should succeed"));
    }

    #[test]
    fn test_validate_password_too_short() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("1234567").is_err());
    }

    #[test]
    fn test_validate_password_too_long() {
        let long = "a".repeat(129);
        assert!(validate_password(&long).is_err());
    }

    #[test]
    fn test_validate_password_valid() {
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("a good password").is_ok());
        assert!(validate_password(&"x".repeat(128)).is_ok());
    }

    #[test]
    fn test_validate_nickname_valid() {
        assert!(validate_nickname("alice").is_ok());
        assert!(validate_nickname("bob_123").is_ok());
        assert!(validate_nickname("user42").is_ok());
        assert!(validate_nickname("abc").is_ok());
    }

    #[test]
    fn test_validate_nickname_too_short() {
        assert!(validate_nickname("ab").is_err());
        assert!(validate_nickname("a").is_err());
    }

    #[test]
    fn test_validate_nickname_too_long() {
        let long = "a".repeat(31);
        assert!(validate_nickname(&long).is_err());
    }

    #[test]
    fn test_validate_nickname_leading_trailing_underscore() {
        assert!(validate_nickname("_alice").is_err());
        assert!(validate_nickname("alice_").is_err());
        assert!(validate_nickname("_alice_").is_err());
    }

    #[test]
    fn test_validate_nickname_invalid_chars() {
        assert!(validate_nickname("Alice").is_err()); // uppercase
        assert!(validate_nickname("al ice").is_err()); // space
        assert!(validate_nickname("al-ice").is_err()); // hyphen
        assert!(validate_nickname("al.ice").is_err()); // dot
        assert!(validate_nickname("al@ice").is_err()); // special char
    }

    #[test]
    fn test_dummy_verify_does_not_panic() {
        dummy_verify();
    }
}
