//! Server-side encryption using AES-256-GCM
//!
//! Messages are encrypted at rest in ScyllaDB to protect against database breaches.
//! The server CAN read messages (no E2EE for general chat).

use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as Base64, Engine};
use rand::RngCore;

/// AES-256-GCM key size (32 bytes)
pub const KEY_SIZE: usize = 32;

/// AES-GCM nonce size (12 bytes)
pub const NONCE_SIZE: usize = 12;

/// Encrypt plaintext with AES-256-GCM
///
/// Returns: nonce || ciphertext (combined)
pub fn encrypt(plaintext: &[u8], key: &[u8; KEY_SIZE]) -> Result<Vec<u8>, EncryptionError> {
    let cipher = Aes256Gcm::new(key.into());

    // Generate random nonce
    let mut nonce_bytes = [0u8; NONCE_SIZE];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    // Encrypt
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| EncryptionError::EncryptionFailed)?;

    // Prepend nonce to ciphertext
    let mut result = Vec::with_capacity(NONCE_SIZE + ciphertext.len());
    result.extend_from_slice(&nonce_bytes);
    result.extend_from_slice(&ciphertext);

    Ok(result)
}

/// Decrypt ciphertext with AES-256-GCM
///
/// Expects: nonce || ciphertext (combined)
pub fn decrypt(encrypted: &[u8], key: &[u8; KEY_SIZE]) -> Result<Vec<u8>, EncryptionError> {
    if encrypted.len() < NONCE_SIZE {
        return Err(EncryptionError::InvalidCiphertext);
    }

    let cipher = Aes256Gcm::new(key.into());

    // Extract nonce and ciphertext
    let (nonce_bytes, ciphertext) = encrypted.split_at(NONCE_SIZE);
    let nonce = Nonce::from_slice(nonce_bytes);

    // Decrypt
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| EncryptionError::DecryptionFailed)
}

/// Parse base64-encoded AES key from config
pub fn parse_key_from_base64(base64_key: &str) -> Result<[u8; KEY_SIZE], EncryptionError> {
    let bytes = Base64
        .decode(base64_key)
        .map_err(|_| EncryptionError::InvalidKey)?;

    if bytes.len() != KEY_SIZE {
        return Err(EncryptionError::InvalidKeySize);
    }

    let mut key = [0u8; KEY_SIZE];
    key.copy_from_slice(&bytes);
    Ok(key)
}

/// Generate a random AES-256 key (for testing/initialization)
pub fn generate_key() -> [u8; KEY_SIZE] {
    let mut key = [0u8; KEY_SIZE];
    OsRng.fill_bytes(&mut key);
    key
}

/// Encode key as base64 for config storage
pub fn encode_key_to_base64(key: &[u8; KEY_SIZE]) -> String {
    Base64.encode(key)
}

#[derive(Debug, thiserror::Error)]
pub enum EncryptionError {
    #[error("encryption failed")]
    EncryptionFailed,

    #[error("decryption failed - invalid ciphertext or wrong key")]
    DecryptionFailed,

    #[error("invalid ciphertext format")]
    InvalidCiphertext,

    #[error("invalid key format")]
    InvalidKey,

    #[error("invalid key size - expected 32 bytes")]
    InvalidKeySize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key = generate_key();
        let plaintext = b"Hello, World!";

        let encrypted = encrypt(plaintext, &key).expect("Encryption failed");
        let decrypted = decrypt(&encrypted, &key).expect("Decryption failed");

        assert_eq!(plaintext, &decrypted[..]);
    }

    #[test]
    fn test_encrypted_has_nonce() {
        let key = generate_key();
        let plaintext = b"test message";

        let encrypted = encrypt(plaintext, &key).expect("Encryption failed");

        // Should have nonce + ciphertext + auth tag
        assert!(encrypted.len() > plaintext.len() + NONCE_SIZE);
    }

    #[test]
    fn test_different_nonces() {
        let key = generate_key();
        let plaintext = b"same message";

        let encrypted1 = encrypt(plaintext, &key).expect("Encryption failed");
        let encrypted2 = encrypt(plaintext, &key).expect("Encryption failed");

        // Different nonces should produce different ciphertexts
        assert_ne!(encrypted1, encrypted2);

        // But both should decrypt correctly
        let decrypted1 = decrypt(&encrypted1, &key).expect("Decryption failed");
        let decrypted2 = decrypt(&encrypted2, &key).expect("Decryption failed");
        assert_eq!(decrypted1, decrypted2);
        assert_eq!(plaintext, &decrypted1[..]);
    }

    #[test]
    fn test_wrong_key_fails() {
        let key1 = generate_key();
        let key2 = generate_key();
        let plaintext = b"secret message";

        let encrypted = encrypt(plaintext, &key1).expect("Encryption failed");
        let result = decrypt(&encrypted, &key2);

        assert!(result.is_err());
        assert!(matches!(result, Err(EncryptionError::DecryptionFailed)));
    }

    #[test]
    fn test_invalid_ciphertext() {
        let key = generate_key();
        let invalid = b"too short";

        let result = decrypt(invalid, &key);
        assert!(result.is_err());
        assert!(matches!(result, Err(EncryptionError::InvalidCiphertext)));
    }

    #[test]
    fn test_key_base64_encoding() {
        let key = generate_key();
        let encoded = encode_key_to_base64(&key);
        let decoded = parse_key_from_base64(&encoded).expect("Failed to parse key");

        assert_eq!(key, decoded);
    }

    #[test]
    fn test_invalid_base64_key() {
        let result = parse_key_from_base64("invalid!!!base64");
        assert!(result.is_err());
        assert!(matches!(result, Err(EncryptionError::InvalidKey)));
    }

    #[test]
    fn test_wrong_key_size() {
        let short_key = Base64.encode(b"tooshort");
        let result = parse_key_from_base64(&short_key);
        assert!(result.is_err());
        assert!(matches!(result, Err(EncryptionError::InvalidKeySize)));
    }

    #[test]
    fn test_empty_message() {
        let key = generate_key();
        let plaintext = b"";

        let encrypted = encrypt(plaintext, &key).expect("Encryption failed");
        let decrypted = decrypt(&encrypted, &key).expect("Decryption failed");

        assert_eq!(plaintext, &decrypted[..]);
    }

    #[test]
    fn test_large_message() {
        let key = generate_key();
        let plaintext = vec![0x42u8; 10000]; // 10KB of data

        let encrypted = encrypt(&plaintext, &key).expect("Encryption failed");
        let decrypted = decrypt(&encrypted, &key).expect("Decryption failed");

        assert_eq!(plaintext, decrypted);
    }
}
