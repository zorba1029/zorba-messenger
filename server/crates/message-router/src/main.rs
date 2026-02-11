//! Message Router - Central message processing service

use anyhow::Result;
use messenger_common::load_config;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod persistence;
mod router;
mod routing;
mod sequence;

use router::MessageRouter;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "message_router=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    info!("Starting Message Router...");

    // Load configuration
    let config = load_config()?;
    info!("Configuration loaded");

    // Create and run message router
    let router = MessageRouter::new(config).await?;
    info!("Message router initialized");

    router.run().await?;

    info!("Message router shut down");
    Ok(())
}
