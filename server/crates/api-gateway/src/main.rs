//! API Gateway - HTTP REST entry point

use axum::{http::Method, middleware as axum_middleware, Router};
use rdkafka::producer::FutureProducer;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::{Any, CorsLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod health;
mod middleware;
mod openapi;
mod routes;
mod state;

use state::AppState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "api_gateway=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load config
    let config = messenger_common::load_config()?;

    tracing::info!(
        "Starting API Gateway on {}:{}",
        config.server.host,
        config.server.port
    );

    // Connect to PostgreSQL
    let pg_pool = sqlx::PgPool::connect(&config.database.pg_url).await?;
    tracing::info!("Connected to PostgreSQL");

    // Connect to Redis
    let redis_client = redis::Client::open(config.redis.url.as_str())?;
    let redis = redis_client.get_connection_manager().await?;
    tracing::info!("Connected to Redis");

    // Connect to ScyllaDB
    let scylla_session = scylla::SessionBuilder::new()
        .known_nodes(&config.database.scylla_hosts)
        .build()
        .await?;
    scylla_session
        .use_keyspace(&config.database.scylla_keyspace, false)
        .await?;
    let scylla = Arc::new(scylla_session);
    tracing::info!("Connected to ScyllaDB");

    // Initialize auth service
    let auth_service = Arc::new(messenger_auth_service::AuthService::new(
        pg_pool.clone(),
        redis.clone(),
        config.clone(),
    ));

    // Initialize group service
    let group_service = Arc::new(messenger_group_service::GroupService::new(
        pg_pool.clone(),
        scylla.clone(),
        redis.clone(),
    ));

    // Initialize search service
    let encryption_key =
        messenger_common::crypto::parse_key_from_base64(&config.encryption.aes_key_base64)
            .map_err(|e| anyhow::anyhow!("failed to parse encryption key: {}", e))?;
    let search_service = Arc::new(messenger_search_service::SearchService::new(
        scylla.clone(),
        encryption_key,
    ));
    tracing::info!("Initialized search service");

    // Initialize Kafka producer for message actions
    let kafka_producer: FutureProducer = rdkafka::ClientConfig::new()
        .set("bootstrap.servers", config.kafka.brokers.join(","))
        .set("message.timeout.ms", "5000")
        .create()
        .map_err(|e| anyhow::anyhow!("failed to create kafka producer: {}", e))?;
    let kafka_producer = Arc::new(kafka_producer);
    tracing::info!("Initialized Kafka producer");

    // Initialize storage service for media uploads
    let storage_service = messenger_media_service::StorageService::new(
        &config.storage.endpoint,
        &config.storage.bucket,
        &config.storage.access_key,
        &config.storage.secret_key,
        &config.storage.region,
    )
    .map_err(|e| anyhow::anyhow!("failed to initialize storage: {}", e))?;

    // Initialize media service
    let media_service = Arc::new(messenger_media_service::MediaService::new(
        pg_pool.clone(),
        storage_service,
    ));
    tracing::info!("Media service initialized");

    // Initialize push service (dev mode)
    let push_service = Arc::new(messenger_push_service::PushService::new(
        pg_pool.clone(),
        true, // dev_mode
    ));
    tracing::info!("Push service initialized (dev mode)");

    // Create app state
    let app_state = AppState {
        auth_service: auth_service.clone(),
        group_service,
        search_service,
        media_service,
        push_service,
        kafka_producer,
        pg_pool: pg_pool.clone(),
        scylla,
        redis,
        encryption_key,
        config: config.clone(),
    };

    // Protected routes (require JWT auth)
    let protected_routes = Router::new()
        .merge(routes::users::user_routes())
        .merge(routes::conversations::conversation_routes())
        .merge(routes::conversation_settings::conversation_settings_routes())
        .merge(routes::contacts::contact_routes())
        .merge(routes::groups::group_routes())
        .merge(routes::messages::message_action_routes())
        .merge(routes::search::search_routes())
        .merge(routes::media::media_routes())
        .merge(routes::devices::device_routes())
        .layer(axum_middleware::from_fn_with_state(
            app_state.clone(),
            middleware::auth::auth_middleware,
        ))
        .with_state(app_state.clone());

    // Public routes (no auth needed)
    let auth_api_routes = messenger_auth_service::routes::auth_routes(auth_service);

    // Build application router
    let app = Router::new()
        .nest("/api/v1", protected_routes)
        .nest("/api/v1", auth_api_routes)
        .merge(health::health_routes())
        .merge(openapi::openapi_routes())
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
                .allow_headers(Any),
        )
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ));

    // Start server
    let addr = SocketAddr::from(([0, 0, 0, 0], config.server.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;

    tracing::info!("API Gateway listening on {}", addr);

    axum::serve(listener, app).await?;

    Ok(())
}
