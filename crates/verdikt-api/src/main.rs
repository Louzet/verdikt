use tracing::info;
use verdikt_api::app;
use verdikt_core::config::AppConfig;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "verdikt_api=debug,verdikt_core=debug,tower_http=debug".into()),
        )
        .with_target(true)
        .init();

    // Load configuration
    let config = AppConfig::load()?;
    let bind_addr = format!("{}:{}", config.app.host, config.app.port);

    info!(
        environment = ?config.app.environment,
        "Starting {} v{}",
        config.app.name,
        env!("CARGO_PKG_VERSION"),
    );

    // Create database pool
    let db_pool = verdikt_core::database::create_pool(&config.database).await?;

    // Run migrations
    verdikt_core::database::run_migrations(&db_pool).await?;

    // Build application
    let app = app::build(config, db_pool);

    // Start server
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    info!("Listening on {bind_addr}");

    axum::serve(listener, app).await?;

    Ok(())
}
