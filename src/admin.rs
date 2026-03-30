use axum::{
    Extension, Router,
    extract::{Request, State},
    middleware::{self, Next},
    response::Response,
    routing::post,
};

use crate::{auth::Permissions, error::AppError, state::AppState};

/// The router for the admin interface.
pub fn admin_router(state: AppState) -> Router {
    Router::new()
        .route("/refresh_models", post(refresh_models))
        .route_layer(middleware::from_fn(require_admin))
        .with_state(state)
}

/// Refreshes model lists across all providers.
async fn refresh_models(State(app_state): State<AppState>) -> Result<&'static str, AppError> {
    app_state.refresh_models().await.map(|()| "ok")
}

/// Requires admin permissions to access.
///
/// # Errors
///
/// Returns an error if the user does not have admin permissions.
pub async fn require_admin(
    Extension(perms): Extension<Permissions>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    perms.require_admin()?;
    let response = next.run(request).await;

    Ok(response)
}
