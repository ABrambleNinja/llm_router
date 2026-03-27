use axum::{Router, extract::State, routing::post};

use crate::{error::AppError, state::AppState};

/// The router for the admin interface.
pub fn admin_router(app_state: AppState) -> Router {
    Router::new()
        .route("/refresh_models", post(refresh_models))
        .with_state(app_state)
}

/// Refreshes model lists across all providers.
async fn refresh_models(State(app_state): State<AppState>) -> Result<&'static str, AppError> {
    app_state.refresh_models().await.map(|()| "ok")
}
