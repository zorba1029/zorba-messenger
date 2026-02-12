use messenger_common::UserId;
use serde::{Deserialize, Serialize};

/// Push notification to send to a user
pub struct PushNotification {
    pub recipient_id: UserId,
    pub title: String,
    pub body: String,
    pub data: PushData,
}

/// Data payload for push notifications
#[derive(Debug, Serialize)]
pub struct PushData {
    pub conversation_id: String,
    pub message_id: String,
    pub sender_id: String,
    /// "message", "group_invite", "call"
    pub notification_type: String,
}

/// Device info from database
pub struct DeviceInfo {
    pub id: uuid::Uuid,
    pub user_id: UserId,
    pub device_name: Option<String>,
    pub platform: Option<String>,
    pub push_token: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub last_active_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Request to register a device
#[derive(Debug, Deserialize)]
pub struct RegisterDeviceRequest {
    pub device_name: Option<String>,
    pub platform: String,
    pub push_token: Option<String>,
}

/// Response after device registration
#[derive(Debug, Serialize)]
pub struct DeviceResponse {
    pub id: String,
    pub device_name: Option<String>,
    pub platform: String,
    pub push_token: Option<String>,
    pub created_at: String,
}

impl From<DeviceInfo> for DeviceResponse {
    fn from(d: DeviceInfo) -> Self {
        Self {
            id: d.id.to_string(),
            device_name: d.device_name,
            platform: d.platform.unwrap_or_default(),
            push_token: d.push_token,
            created_at: d.created_at.to_rfc3339(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use uuid::Uuid;

    #[test]
    fn test_device_info_to_response() {
        let device = DeviceInfo {
            id: Uuid::now_v7(),
            user_id: UserId::new(),
            device_name: Some("iPhone 15".to_string()),
            platform: Some("ios".to_string()),
            push_token: Some("apns-token-123".to_string()),
            created_at: Utc::now(),
            last_active_at: Some(Utc::now()),
        };

        let resp = DeviceResponse::from(device);
        assert_eq!(resp.device_name, Some("iPhone 15".to_string()));
        assert_eq!(resp.platform, "ios");
        assert_eq!(resp.push_token, Some("apns-token-123".to_string()));
        assert!(!resp.id.is_empty());
        assert!(!resp.created_at.is_empty());
    }

    #[test]
    fn test_device_info_to_response_no_platform() {
        let device = DeviceInfo {
            id: Uuid::now_v7(),
            user_id: UserId::new(),
            device_name: None,
            platform: None,
            push_token: None,
            created_at: Utc::now(),
            last_active_at: None,
        };

        let resp = DeviceResponse::from(device);
        assert_eq!(resp.device_name, None);
        assert_eq!(resp.platform, "");
        assert_eq!(resp.push_token, None);
    }

    #[test]
    fn test_push_data_serialization() {
        let data = PushData {
            conversation_id: "conv-123".to_string(),
            message_id: "msg-456".to_string(),
            sender_id: "user-789".to_string(),
            notification_type: "message".to_string(),
        };

        let json = serde_json::to_string(&data).expect("Failed to serialize PushData");
        assert!(json.contains("\"conversation_id\":\"conv-123\""));
        assert!(json.contains("\"notification_type\":\"message\""));
    }
}
