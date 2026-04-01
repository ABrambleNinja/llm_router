use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde::Deserialize;

use crate::{
    error::AppError,
    json::UnstructuredData,
    llm,
    state::{
        AppState,
        client::ForwardedResponse,
        provider::{ProviderManager, RequestModelName},
    },
};

#[expect(
    clippy::doc_markdown,
    reason = "`OpenAI` is not the name of a struct that needs to be linked"
)]
/// The router that implements (a subset of) the OpenAI spec.
pub fn router(app_state: AppState) -> Router {
    Router::new()
        .route("/models", get(get_models))
        .route("/chat/completions", post(handle_chat_completions))
        .with_state(app_state)
}

/// Gets all models for all providers.
async fn get_models(State(providers): State<ProviderManager>) -> Json<llm::response::ModelList> {
    Json(providers.read().await.get_models())
}

/// Forwards a chat completion request to the relevant upstream provider.
async fn handle_chat_completions(
    State(app_state): State<AppState>,
    Json(payload): Json<RawChatCompletion>,
) -> Result<ForwardedResponse, AppError> {
    app_state.handle_chat_completion(payload).await
}

/// The payload for a chat completion request.
/// Expects the model name to be a [`RequestModelName`].
#[derive(Deserialize)]
pub struct RawChatCompletion {
    pub model: RequestModelName,

    #[serde(flatten)]
    pub data: UnstructuredData,
}
