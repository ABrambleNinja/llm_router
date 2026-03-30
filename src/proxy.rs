use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::State,
    response::Response,
    routing::{get, post},
};
use serde::Deserialize;

use crate::{
    error::AppError,
    llm::*,
    state::{
        AppState,
        provider::{ProviderAndModelName, ProviderManager, ProviderName},
    },
};

#[expect(
    clippy::doc_markdown,
    reason = "`OpenAI` is not the name of a struct that needs to be linked"
)]
/// The router that implements (a subset of) the OpenAI spec.
pub fn proxy_router(app_state: AppState) -> Router {
    Router::new()
        .route("/models", get(get_models))
        .route("/chat/completions", post(handle_chat_completions))
        .with_state(app_state)
}

/// Gets all models for all providers.
async fn get_models(State(providers): State<ProviderManager>) -> Json<response::ModelList> {
    Json(providers.get_models().await)
}

/// Forwards a chat completion request to the relevant upstream provider.
async fn handle_chat_completions(
    State(app_state): State<AppState>,
    Json(payload): Json<ChatCompletionWithProvider>,
) -> Result<Response, AppError> {
    let (provider, payload) = payload.extract_provider();

    app_state.execute_raw(&provider, payload).await
}

/// The payload for a chat completion request.
/// Expects the model name to be of the format `provider/upstream_model_name`
#[derive(Deserialize)]
struct ChatCompletionWithProvider {
    model: ProviderAndModelName,

    #[serde(flatten)]
    extra: HashMap<String, serde_json::Value>,
}

impl ChatCompletionWithProvider {
    /// Removes the provider name from the provider and model name provided.
    /// Returns both the provider name, as well as a `ChatCompletion` request
    /// for the upstream.
    pub fn extract_provider(self) -> (ProviderName, request::ChatCompletion) {
        let provider = self.model.provider;
        let model = self.model.model;

        let upstream_request = request::ChatCompletion {
            model,
            extra: self.extra,
        };

        (provider, upstream_request)
    }
}
