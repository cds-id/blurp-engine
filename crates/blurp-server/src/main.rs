mod state;

use blurp_core::BlurpConfig;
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

    // TODO: init pools, providers, migrations, router, worker
    // Placeholder server
    let app =
        axum::Router::new().route("/health", axum::routing::get(|| async { "ok" }));

    let listener = TcpListener::bind(&config.server.bind_addr).await?;
    tracing::info!("Listening on {}", config.server.bind_addr);
    axum::serve(listener, app).await?;

    Ok(())
}
