pub mod auth;
pub mod couple;
pub mod me;

use axum::{extract::State, http::StatusCode};

use crate::AppState;

/// Healthy only when the database answers.
pub async fn health(State(state): State<AppState>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => StatusCode::OK,
        Err(e) => {
            tracing::error!(error = ?e, "health check failed");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}
