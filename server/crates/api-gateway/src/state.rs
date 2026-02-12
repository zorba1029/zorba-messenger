//! Application state shared across all handlers

use messenger_auth_service::AuthService;
use messenger_common::AppConfig;
use messenger_group_service::GroupService;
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
    pub kafka_producer: Arc<FutureProducer>,
    pub pg_pool: sqlx::PgPool,
    pub scylla: Arc<scylla::Session>,
    pub config: AppConfig,
}
