//! Health check endpoints

use axum::{http::StatusCode, routing::get, Json, Router};
use serde::Serialize;

#[derive(Serialize)]
struct HealthResponse {
    status: String,
}

#[derive(Serialize)]
struct ReadinessResponse {
    status: String,
    checks: ReadinessChecks,
}

#[derive(Serialize)]
struct ReadinessChecks {
    database: String,
    redis: String,
}

/// Health routes
pub fn health_routes() -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
}

/// GET /health - Liveness check
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

/// GET /ready - Readiness check
async fn ready() -> (StatusCode, Json<ReadinessResponse>) {
    // TODO: Actually check DB, Redis, Kafka connectivity
    let response = ReadinessResponse {
        status: "ok".to_string(),
        checks: ReadinessChecks {
            database: "ok".to_string(),
            redis: "ok".to_string(),
        },
    };

    (StatusCode::OK, Json(response))
}
