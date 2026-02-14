//! Presence Server — standalone HTTP service for presence and typing indicators

use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use messenger_presence_service::routes::presence_routes;
use messenger_presence_service::PresenceService;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "presence_server=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load config
    let config = messenger_common::load_config()?;

    // Determine port: PRESENCE_PORT env var > config.presence.port
    let port: u16 = std::env::var("PRESENCE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(config.presence.port);

    tracing::info!("Starting Presence Server on port {port}");

    // Create presence service
    let service = PresenceService::new(&config.redis.url).await?;
    let state = Arc::new(service);

    tracing::info!("Connected to Redis at {}", config.redis.url);

    // Build router
    let app = presence_routes()
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    // Start server
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;

    tracing::info!("Presence Server listening on {addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("Presence Server shut down gracefully");

    Ok(())
}

async fn shutdown_signal() {
    if let Err(e) = tokio::signal::ctrl_c().await {
        tracing::error!("Failed to install CTRL+C signal handler: {e}");
        return;
    }
    tracing::info!("Received shutdown signal");
}
