//! Centralized Redis key patterns for all services.
//!
//! Every Redis key used in the system is defined here to ensure consistency
//! and prevent typos across crates.

use crate::{ConversationId, UserId};

/// User presence status hash.
/// Type: HASH {status, server_id, last_seen, device_id}
/// TTL: 5 minutes (refreshed by heartbeat)
pub fn presence(user_id: &UserId) -> String {
    format!("presence:{}", user_id)
}

/// Maps a user to the connection-server they are connected to.
/// Type: STRING (server_id)
/// TTL: 5 minutes (refreshed by heartbeat)
pub fn user_server(user_id: &UserId) -> String {
    format!("user_server:{}", user_id)
}

/// Last-seen timestamp for offline users.
/// Type: STRING (unix ms timestamp)
/// TTL: none (persists until overwritten)
pub fn last_seen(user_id: &UserId) -> String {
    format!("last_seen:{}", user_id)
}

/// Typing indicator for a user in a conversation.
/// Type: STRING ("1")
/// TTL: 5 seconds (auto-expires)
pub fn typing(conversation_id: &ConversationId, user_id: &UserId) -> String {
    format!("typing:{}:{}", conversation_id, user_id)
}

/// Scan pattern for all typing indicators in a conversation.
/// Used with Redis KEYS or SCAN commands.
pub fn typing_scan(conversation_id: &ConversationId) -> String {
    format!("typing:{}:*", conversation_id)
}

/// Rate limiter for typing events (1 per second per user per conversation).
/// Type: STRING (unix ms timestamp)
/// TTL: 1 second
pub fn typing_rate(conversation_id: &ConversationId, user_id: &UserId) -> String {
    format!("typing_rate:{}:{}", conversation_id, user_id)
}

/// OTP code stored during phone verification.
/// Type: STRING (6-digit code)
/// TTL: 5 minutes
pub fn otp(phone_hash: &str) -> String {
    format!("otp:{}", phone_hash)
}

/// Rate limiter for OTP requests (max 5 per hour per phone).
/// Type: STRING (request count)
/// TTL: 1 hour
pub fn otp_rate_limit(phone_hash: &str) -> String {
    format!("otp_rate_limit:{}", phone_hash)
}

/// Atomic sequence counter for a conversation.
/// Type: STRING (i64, incremented via INCR)
/// TTL: none (persists forever)
pub fn conversation_seq(conversation_id: &ConversationId) -> String {
    format!("conversation:{}:seq", conversation_id)
}

/// Rate limiter for group creation (max 10 per day per user).
/// Type: STRING (count, incremented via INCR)
/// TTL: 24 hours
pub fn group_create_rate(user_id: &UserId) -> String {
    format!("group_create_rate:{}", user_id)
}

/// Set of user IDs that have blocked this user.
/// Type: SET (user_id strings)
/// TTL: none (persists until explicitly removed)
/// Used by message-router for O(1) block check: SISMEMBER blocked_by:{recipient} sender_id
pub fn blocked_by(user_id: &UserId) -> String {
    format!("blocked_by:{}", user_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_presence_key() {
        let user_id = UserId(Uuid::nil());
        assert_eq!(
            presence(&user_id),
            "presence:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn test_user_server_key() {
        let user_id = UserId(Uuid::nil());
        assert_eq!(
            user_server(&user_id),
            "user_server:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn test_last_seen_key() {
        let user_id = UserId(Uuid::nil());
        assert_eq!(
            last_seen(&user_id),
            "last_seen:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn test_typing_key() {
        let conv_id = ConversationId(Uuid::nil());
        let user_id = UserId(Uuid::nil());
        assert_eq!(
            typing(&conv_id, &user_id),
            "typing:00000000-0000-0000-0000-000000000000:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn test_typing_scan_key() {
        let conv_id = ConversationId(Uuid::nil());
        assert_eq!(
            typing_scan(&conv_id),
            "typing:00000000-0000-0000-0000-000000000000:*"
        );
    }

    #[test]
    fn test_typing_rate_key() {
        let conv_id = ConversationId(Uuid::nil());
        let user_id = UserId(Uuid::nil());
        assert_eq!(
            typing_rate(&conv_id, &user_id),
            "typing_rate:00000000-0000-0000-0000-000000000000:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn test_otp_key() {
        assert_eq!(otp("abc123"), "otp:abc123");
    }

    #[test]
    fn test_otp_rate_limit_key() {
        assert_eq!(otp_rate_limit("abc123"), "otp_rate_limit:abc123");
    }

    #[test]
    fn test_conversation_seq_key() {
        let conv_id = ConversationId(Uuid::nil());
        assert_eq!(
            conversation_seq(&conv_id),
            "conversation:00000000-0000-0000-0000-000000000000:seq"
        );
    }

    #[test]
    fn test_group_create_rate_key() {
        let user_id = UserId(Uuid::nil());
        assert_eq!(
            group_create_rate(&user_id),
            "group_create_rate:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn test_blocked_by_key() {
        let user_id = UserId(Uuid::nil());
        assert_eq!(
            blocked_by(&user_id),
            "blocked_by:00000000-0000-0000-0000-000000000000"
        );
    }
}
