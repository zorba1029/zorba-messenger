//! Connection Server - WebSocket gateway for realtime messaging

use anyhow::Result;
use messenger_common::load_config;
use std::net::SocketAddr;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod kafka;
mod keepalive;
mod presence;
mod server;
mod ws;

use server::ConnectionServer;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "connection_server=debug,tower_http=debug,axum=trace".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    info!("Starting Connection Server...");

    // Load configuration
    let config = load_config()?;
    info!("Configuration loaded successfully");

    // Create server instance
    let server = ConnectionServer::new(config.clone()).await?;
    info!("Connection server initialized");

    // Bind server address
    let addr: SocketAddr = format!("{}:{}", config.server.host, config.server.port)
        .parse()
        .expect("Invalid server address");

    info!("Starting HTTP server on {}", addr);

    // Start server with graceful shutdown
    server.run(addr).await?;

    info!("Connection server shut down gracefully");
    Ok(())
}
