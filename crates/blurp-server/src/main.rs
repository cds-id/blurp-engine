mod state;

use blurp_auth::AuthHandlers;
use blurp_core::BlurpConfig;
use sqlx::postgres::PgPoolOptions;
use blurp_auth::AppState;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load config
    let config = BlurpConfig::load()?;

    // Init tracing
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .json()
        .init();

    tracing::info!("Starting Blurp Engine");

    // Init database pool
    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database.url)
        .await?;

    tracing::info!("Connected to database");

    // Init Redis client
    let redis = redis::Client::open(config.redis.url.clone())?;
    tracing::info!("Connected to Redis");

    let state = AppState {
        db,
        redis,
        config: Arc::new(config.clone()),
    };

    // Build router
    let app = axum::Router::new()
        .route("/health", axum::routing::get(|| async { "ok" }))
        .route("/api/auth/magic-link", axum::routing::post(AuthHandlers::request_magic_link))
        .route("/api/auth/callback", axum::routing::post(AuthHandlers::magic_link_callback))
        .route("/api/auth/register", axum::routing::post(AuthHandlers::register))
        .route("/api/auth/login", axum::routing::post(AuthHandlers::login))
        .route("/api/auth/logout", axum::routing::post(AuthHandlers::logout))
        .with_state(state);

    let listener = TcpListener::bind(&config.server.bind_addr).await?;
    tracing::info!("Listening on {}", config.server.bind_addr);
    axum::serve(listener, app).await?;

    Ok(())
}
