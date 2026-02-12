//! Common types and utilities shared across all server crates

pub mod config;
pub mod crypto;
pub mod error;
pub mod id;
pub mod proto;
pub mod redis_keys;
pub mod time;

// Re-export commonly used types
pub use config::{load_config, AppConfig};
pub use error::{AppError, ErrorResponse};
pub use id::{ConversationId, EventId, GroupId, MessageId, UserId};
pub use proto::*;
pub use time::*;

// Re-export generated protobuf types
pub mod gen;
