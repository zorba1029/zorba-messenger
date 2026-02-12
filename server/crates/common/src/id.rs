//! UUIDv7 newtype wrappers for type-safe IDs
//!
//! All IDs in the system use UUIDv7 (RFC 9562) for time-sortability.
//! Never use UUIDv4.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use uuid::Uuid;

/// Generate a new UUIDv7 (time-sortable, RFC 9562)
pub fn new_v7() -> Uuid {
    Uuid::now_v7()
}

/// Extract millisecond timestamp from UUIDv7
pub fn timestamp_ms(id: &Uuid) -> Option<i64> {
    id.get_timestamp().map(|ts| {
        let (seconds, _) = ts.to_unix();
        seconds as i64 * 1000
    })
}

/// Macro to define UUIDv7 newtype wrappers
macro_rules! uuid_newtype {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// Create a new ID with UUIDv7
            pub fn new() -> Self {
                Self(new_v7())
            }

            /// Get the underlying UUID
            pub fn as_uuid(&self) -> &Uuid {
                &self.0
            }

            /// Extract millisecond timestamp from this ID
            pub fn timestamp_ms(&self) -> Option<i64> {
                timestamp_ms(&self.0)
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0.hyphenated())
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Ok(Self(Uuid::parse_str(s)?))
            }
        }

        impl From<Uuid> for $name {
            fn from(uuid: Uuid) -> Self {
                Self(uuid)
            }
        }

        impl From<$name> for Uuid {
            fn from(id: $name) -> Self {
                id.0
            }
        }
    };
}

// Define all ID types
uuid_newtype!(MessageId);
uuid_newtype!(UserId);
uuid_newtype!(ConversationId);
uuid_newtype!(EventId);
uuid_newtype!(GroupId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_v7_is_time_sortable() {
        let id1 = new_v7();
        std::thread::sleep(std::time::Duration::from_millis(10));
        let id2 = new_v7();

        // UUIDv7 should be sortable by time
        assert!(id1 < id2);
    }

    #[test]
    fn test_message_id_creation() {
        let id = MessageId::new();
        assert!(id.timestamp_ms().is_some());
    }

    #[test]
    fn test_message_id_display() {
        let id = MessageId::new();
        let s = id.to_string();
        // UUIDv7 should be hyphenated format
        assert_eq!(s.len(), 36);
        assert_eq!(s.chars().filter(|&c| c == '-').count(), 4);
    }

    #[test]
    fn test_message_id_from_str() {
        let id = MessageId::new();
        let s = id.to_string();
        let parsed: MessageId = s.parse().expect("Failed to parse UUID");
        assert_eq!(id, parsed);
    }

    #[test]
    fn test_serde_roundtrip() {
        let id = UserId::new();
        let json = serde_json::to_string(&id).expect("Failed to serialize");
        let parsed: UserId = serde_json::from_str(&json).expect("Failed to deserialize");
        assert_eq!(id, parsed);
    }

    #[test]
    fn test_from_uuid() {
        let uuid = new_v7();
        let id = ConversationId::from(uuid);
        assert_eq!(id.0, uuid);

        let back: Uuid = id.into();
        assert_eq!(back, uuid);
    }

    #[test]
    fn test_all_id_types() {
        let msg_id = MessageId::new();
        let user_id = UserId::new();
        let conv_id = ConversationId::new();
        let evt_id = EventId::new();

        // All should have timestamps
        assert!(msg_id.timestamp_ms().is_some());
        assert!(user_id.timestamp_ms().is_some());
        assert!(conv_id.timestamp_ms().is_some());
        assert!(evt_id.timestamp_ms().is_some());

        // All should be different
        assert_ne!(msg_id.0, user_id.0);
        assert_ne!(user_id.0, conv_id.0);
        assert_ne!(conv_id.0, evt_id.0);
    }
}
