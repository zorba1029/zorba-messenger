//! Connection Server core implementation

use crate::{kafka::KafkaService, presence::PresenceService, ws};
use anyhow::Result;
use axum::{routing::get, Router};
use dashmap::DashMap;
use messenger_common::{AppConfig, UserId};
use rdkafka::producer::FutureProducer;
use redis::aio::MultiplexedConnection;
use std::{net::SocketAddr, sync::Arc};
use tokio::sync::mpsc;
use tracing::{error, info};

/// WebSocket message sender handle — carries axum WS Message directly
/// so that Ping/Pong frames are preserved (not wrapped in Binary)
pub type WsSender = mpsc::Sender<axum::extract::ws::Message>;

/// Shared server state
#[derive(Clone)]
pub struct ServerState {
    /// Active WebSocket connections: UserId → sender
    pub connections: Arc<DashMap<UserId, WsSender>>,
    /// Unique server instance ID (for Kafka routing)
    pub server_id: String,
    /// Kafka producer for messages.inbound
    pub kafka_producer: Arc<FutureProducer>,
    /// Redis connection (used by Pub/Sub subscriber via config URL)
    #[allow(dead_code)]
    pub redis: Arc<tokio::sync::Mutex<MultiplexedConnection>>,
    /// Application configuration
    pub config: AppConfig,
    /// URL of the standalone presence-server (e.g., "http://localhost:9093")
    pub presence_url: String,
}

/// Connection server main struct
pub struct ConnectionServer {
    state: ServerState,
    kafka_service: KafkaService,
    presence_service: PresenceService,
}

impl ConnectionServer {
    /// Create a new connection server
    pub async fn new(config: AppConfig) -> Result<Self> {
        // Get server ID from environment or use default
        let server_id = std::env::var("SERVER_ID")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| config.server.server_id.clone());

        info!("Server ID: {}", server_id);

        // Initialize Kafka producer
        let kafka_producer = KafkaService::create_producer(&config)?;
        info!("Kafka producer initialized");

        // Initialize Redis connection
        let redis_client = redis::Client::open(config.redis.url.as_str())?;
        let redis = redis_client.get_multiplexed_async_connection().await?;
        info!("Redis connection established");

        // Read presence-server URL from config (env var PRESENCE_URL can override)
        let presence_url =
            std::env::var("PRESENCE_URL").unwrap_or_else(|_| config.presence.url.clone());
        info!("Presence server URL: {}", presence_url);

        // Create shared state
        let state = ServerState {
            connections: Arc::new(DashMap::new()),
            server_id: server_id.clone(),
            kafka_producer: Arc::new(kafka_producer),
            redis: Arc::new(tokio::sync::Mutex::new(redis)),
            config: config.clone(),
            presence_url,
        };

        // Initialize Kafka service
        let kafka_service = KafkaService::new(state.clone()).await?;

        // Initialize presence service
        let presence_service = PresenceService::new(state.presence_url.clone(), state.clone());

        Ok(Self {
            state,
            kafka_service,
            presence_service,
        })
    }

    /// Run the server
    pub async fn run(self, addr: SocketAddr) -> Result<()> {
        // Start background services
        let kafka_handle = tokio::spawn(async move {
            if let Err(e) = self.kafka_service.run().await {
                error!("Kafka service error: {}", e);
            }
        });

        let presence_handle = tokio::spawn({
            let presence_service = self.presence_service.clone();
            async move {
                if let Err(e) = presence_service.run_heartbeat().await {
                    error!("Presence service error: {}", e);
                }
            }
        });

        // Build the Axum app
        let app = Router::new()
            .route("/ws", get(ws::handle_websocket))
            .route("/health", get(health_check))
            .with_state(self.state);

        info!("HTTP server listening on {}", addr);

        // Run server with graceful shutdown
        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;

        // Wait for background tasks
        kafka_handle.abort();
        presence_handle.abort();

        info!("Server shutdown complete");
        Ok(())
    }
}

/// Health check endpoint
async fn health_check() -> &'static str {
    "OK"
}

/// Graceful shutdown signal handler
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            error!("Failed to install Ctrl+C handler: {}", e);
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(e) => {
                error!("Failed to install SIGTERM handler: {}", e);
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received Ctrl+C, initiating graceful shutdown");
        }
        _ = terminate => {
            info!("Received SIGTERM, initiating graceful shutdown");
        }
    }
}
