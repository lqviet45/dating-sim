pub mod auth;
pub mod config;
pub mod error;
pub mod routes;

use std::sync::Arc;

use axum::{routing::get, Router};
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<config::Config>,
}

impl AppState {
    pub fn new(db: PgPool, config: config::Config) -> Self {
        Self { db, config: Arc::new(config) }
    }
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(routes::health))
        .nest("/api/auth", routes::auth::router())
        .nest("/api/couple", routes::couple::router())
        .route("/api/me", get(routes::me::me))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
