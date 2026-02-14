//! Application state shared across all handlers

use messenger_auth_service::AuthService;
use messenger_common::AppConfig;
use messenger_group_service::GroupService;
use messenger_media_service::MediaService;
use messenger_push_service::PushService;
use messenger_search_service::SearchService;
use rdkafka::producer::FutureProducer;
use std::sync::Arc;

/// Shared application state — all fields intentionally public for handler access
#[derive(Clone)]
#[allow(dead_code)]
pub struct AppState {
    pub auth_service: Arc<AuthService>,
    pub group_service: Arc<GroupService>,
    pub search_service: Arc<SearchService>,
    pub media_service: Arc<MediaService>,
    pub push_service: Arc<PushService>,
    pub kafka_producer: Arc<FutureProducer>,
    pub pg_pool: sqlx::PgPool,
    pub scylla: Arc<scylla::Session>,
    pub redis: redis::aio::ConnectionManager,
    pub encryption_key: [u8; 32],
    pub config: AppConfig,
}
