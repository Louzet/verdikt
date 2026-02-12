use std::sync::Arc;

use axum::Router;
use sqlx::PgPool;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use verdikt_core::config::AppConfig;

use crate::routes;

/// Shared application state available in all handlers via `State`.
#[derive(Debug, Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<AppConfig>,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Verdikt API",
        version = "0.1.0",
        description = "Cron management and monitoring API"
    ),
    paths(
        routes::health::health,
        routes::health::ready,
    ),
    tags(
        (name = "health", description = "Health check endpoints"),
        (name = "auth", description = "Authentication endpoints"),
        (name = "jobs", description = "Cron job management"),
        (name = "agent", description = "Agent communication endpoints"),
    )
)]
struct ApiDoc;

/// Build the full Axum application with all routes and middleware.
pub fn build(config: AppConfig, db: PgPool) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let state = AppState {
        db,
        config: Arc::new(config),
    };

    let api_routes = Router::new()
        .merge(routes::auth::router())
        .merge(routes::jobs::router())
        .merge(routes::agent::router());

    Router::new()
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .merge(routes::health::router())
        .nest("/api/v1", api_routes)
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
