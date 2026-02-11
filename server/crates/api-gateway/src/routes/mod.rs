//! API routes module

pub mod auth;

use axum::Router;

/// Create main application router
pub fn create_router() -> Router {
    Router::new().nest("/api/v1", api_v1_routes())
}

fn api_v1_routes() -> Router {
    Router::new().merge(auth::auth_routes())
}
