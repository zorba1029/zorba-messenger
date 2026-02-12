//! Application state shared across all handlers

use messenger_auth_service::AuthService;
use messenger_common::AppConfig;
use std::sync::Arc;

/// Shared application state
#[derive(Clone)]
pub struct AppState {
    pub auth_service: Arc<AuthService>,
    pub config: AppConfig,
}
