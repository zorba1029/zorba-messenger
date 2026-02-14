//! Application configuration with layered loading
//!
//! Configuration is loaded from:
//! 1. config/default.toml - base defaults
//! 2. config/{environment}.toml - environment-specific overrides
//! 3. Environment variables with prefix APP__
//!
//! Example env var: APP__DATABASE__PG_URL=postgres://...

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Main application configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub kafka: KafkaConfig,
    pub auth: AuthConfig,
    pub storage: StorageConfig,
    pub encryption: EncryptionConfig,
    #[serde(default)]
    pub presence: PresenceConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub server_id: String,
    #[serde(default = "default_max_connections")]
    pub max_connections: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub scylla_hosts: Vec<String>,
    pub scylla_keyspace: String,
    pub pg_url: String,
    #[serde(default = "default_pool_size")]
    pub pg_pool_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedisConfig {
    pub url: String,
    #[serde(default = "default_pool_size")]
    pub pool_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KafkaConfig {
    pub brokers: Vec<String>,
    pub topic_messages_inbound: String,
    pub topic_messages_outbound_prefix: String,
    pub consumer_group_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    pub jwt_secret: String,
    #[serde(default = "default_access_token_ttl")]
    pub access_token_ttl_seconds: i64,
    #[serde(default = "default_refresh_token_ttl")]
    pub refresh_token_ttl_seconds: i64,
    #[serde(default = "default_verification_code_ttl")]
    pub verification_code_ttl_seconds: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub endpoint: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    #[serde(default = "default_region")]
    pub region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionConfig {
    /// Base64-encoded AES-256 key (32 bytes)
    pub aes_key_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresenceConfig {
    #[serde(default = "default_presence_url")]
    pub url: String,
    #[serde(default = "default_presence_port")]
    pub port: u16,
}

impl Default for PresenceConfig {
    fn default() -> Self {
        Self {
            url: default_presence_url(),
            port: default_presence_port(),
        }
    }
}

// Default value functions
fn default_max_connections() -> usize {
    10000
}

fn default_pool_size() -> u32 {
    10
}

fn default_access_token_ttl() -> i64 {
    900 // 15 minutes
}

fn default_refresh_token_ttl() -> i64 {
    2592000 // 30 days
}

fn default_verification_code_ttl() -> i64 {
    300 // 5 minutes
}

fn default_region() -> String {
    "us-east-1".to_string()
}

fn default_presence_url() -> String {
    "http://localhost:9093".to_string()
}

fn default_presence_port() -> u16 {
    9093
}

/// Load configuration with layered approach
pub fn load_config() -> Result<AppConfig, config::ConfigError> {
    let env = std::env::var("APP_ENV").unwrap_or_else(|_| "local".to_string());

    let config_dir = std::env::var("CONFIG_DIR").unwrap_or_else(|_| "config".to_string());

    let config = config::Config::builder()
        // Start with default config
        .add_source(
            config::File::from(PathBuf::from(&config_dir).join("default"))
                .required(true)
                .format(config::FileFormat::Toml),
        )
        // Layer environment-specific config (optional)
        .add_source(
            config::File::from(PathBuf::from(&config_dir).join(&env))
                .required(false)
                .format(config::FileFormat::Toml),
        )
        // Layer environment variables (with prefix APP__ and separator __)
        .add_source(
            config::Environment::with_prefix("APP")
                .separator("__")
                .try_parsing(true),
        )
        .build()?;

    config.try_deserialize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_deserialization() {
        let toml = r#"
            [server]
            host = "0.0.0.0"
            port = 8080
            server_id = "conn-1"

            [database]
            scylla_hosts = ["127.0.0.1:9042"]
            scylla_keyspace = "messenger"
            pg_url = "postgres://localhost/messenger"

            [redis]
            url = "redis://localhost:6379"

            [kafka]
            brokers = ["localhost:9092"]
            topic_messages_inbound = "messages.inbound"
            topic_messages_outbound_prefix = "messages.outbound"
            consumer_group_id = "message-router"

            [auth]
            jwt_secret = "test-secret-key-change-in-production"

            [storage]
            endpoint = "http://localhost:9000"
            bucket = "messenger-media"
            access_key = "minioadmin"
            secret_key = "minioadmin"

            [encryption]
            aes_key_base64 = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="

            [presence]
            url = "http://localhost:9093"
            port = 9093
        "#;

        let config: AppConfig = toml::from_str(toml).expect("Failed to parse config");

        assert_eq!(config.server.host, "0.0.0.0");
        assert_eq!(config.server.port, 8080);
        assert_eq!(config.server.server_id, "conn-1");
        assert_eq!(config.database.scylla_keyspace, "messenger");
        assert_eq!(config.kafka.brokers, vec!["localhost:9092"]);
        assert_eq!(config.presence.url, "http://localhost:9093");
        assert_eq!(config.presence.port, 9093);
    }

    #[test]
    fn test_config_defaults() {
        let toml = r#"
            [server]
            host = "0.0.0.0"
            port = 8080
            server_id = "conn-1"

            [database]
            scylla_hosts = ["127.0.0.1:9042"]
            scylla_keyspace = "messenger"
            pg_url = "postgres://localhost/messenger"

            [redis]
            url = "redis://localhost:6379"

            [kafka]
            brokers = ["localhost:9092"]
            topic_messages_inbound = "messages.inbound"
            topic_messages_outbound_prefix = "messages.outbound"
            consumer_group_id = "message-router"

            [auth]
            jwt_secret = "test-secret"

            [storage]
            endpoint = "http://localhost:9000"
            bucket = "messenger-media"
            access_key = "minioadmin"
            secret_key = "minioadmin"

            [encryption]
            aes_key_base64 = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
        "#;

        let config: AppConfig = toml::from_str(toml).expect("Failed to parse config");

        // Check defaults
        assert_eq!(config.server.max_connections, 10000);
        assert_eq!(config.database.pg_pool_size, 10);
        assert_eq!(config.redis.pool_size, 10);
        assert_eq!(config.auth.access_token_ttl_seconds, 900);
        assert_eq!(config.auth.refresh_token_ttl_seconds, 2592000);
        assert_eq!(config.storage.region, "us-east-1");
        assert_eq!(config.presence.url, "http://localhost:9093");
        assert_eq!(config.presence.port, 9093);
    }
}
