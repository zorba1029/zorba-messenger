//! Request and response types for authentication endpoints

use messenger_common::UserId;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Request to register or login with phone number
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub phone_number: String,
}

/// Response after requesting OTP
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterResponse {
    pub message: String,
    /// In dev mode, includes the OTP code for testing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub otp_code: Option<String>,
}

/// Request to verify OTP code
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyRequest {
    pub phone_number: String,
    pub otp_code: String,
    pub device_name: Option<String>,
    pub platform: Option<String>,
    pub push_token: Option<String>,
}

/// Response after successful verification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub user_id: UserId,
    pub device_id: Uuid,
    pub expires_in: i64,
    pub registration_complete: bool,
}

/// Request to refresh access token
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

/// Response after refreshing token
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
}

/// User profile data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: UserId,
    pub phone_hash: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status_message: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub last_seen_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Device information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: Uuid,
    pub user_id: UserId,
    pub device_name: Option<String>,
    pub platform: Option<String>,
    pub push_token: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub last_active_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Request to login with email/nickname + password
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
}

/// Request to complete registration after OTP verification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompleteRegistrationRequest {
    pub nickname: String,
    pub password: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// Response after completing registration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompleteRegistrationResponse {
    pub user_id: UserId,
    pub nickname: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// Request to check nickname availability
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckNicknameRequest {
    pub nickname: String,
}

/// Response for nickname availability check
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckNicknameResponse {
    pub available: bool,
}
