/// The client for upstream requests.
pub mod client;

/// The provider manager for handling LLM providers.
pub mod provider;

/// Upstream API key management.
pub mod api_keys;

/// Custom models.
pub mod custom_models;

use axum::extract::FromRef;

use crate::{
    auth::ApiKeyStore,
    error::AppError,
    llm::{self, LlmRequest},
    proxy::RawChatCompletion,
    state::client::ForwardedResponse,
};
use client::Client;
use provider::*;

/// The application state, holding the client and provider manager.
#[derive(Clone)]
pub struct AppState {
    client: Client,
    pub providers: ProviderManager,
    auth: ApiKeyStore,
}

impl FromRef<AppState> for ApiKeyStore {
    fn from_ref(state: &AppState) -> Self {
        state.auth.clone()
    }
}

impl FromRef<AppState> for ProviderManager {
    fn from_ref(state: &AppState) -> Self {
        state.providers.clone()
    }
}

impl AppState {
    /// Creates a new `AppState` with the given client and provider manager.
    pub fn new(client: Client, providers: ProviderManager, auth: ApiKeyStore) -> Self {
        Self {
            client,
            providers,
            auth,
        }
    }

    /// Handles a chat completion request by forwarding it to the appropriate
    /// provider.
    ///
    /// # Errors
    ///
    /// Returns an error if the model is not found or if the upstream provider
    /// fails to respond.
    pub async fn handle_chat_completion(
        &self,
        payload: RawChatCompletion,
    ) -> Result<ForwardedResponse, AppError> {
        let RawChatCompletion { model, data } = payload;

        let ModelContext {
            provider_name,
            model_name,
            overrides,
        } = self.providers.read().await.get_model_context(model)?;

        let request = llm::request::ChatCompletion::new(model_name, data).with_overrides(overrides);

        self.execute_raw(&provider_name, request).await
    }

    /// Refreshes the models for all providers.
    ///
    /// # Errors
    ///
    /// Returns an error if any of the providers fail to respond, or respond
    /// with bad data.
    pub async fn refresh_models(&self) -> Result<(), AppError> {
        self.providers
            .write()
            .await
            .refresh_models(&self.client)
            .await
    }

    /// Executes an LLM request, returning the raw HTTP response.
    ///
    /// # Errors
    ///
    /// Returns an error if the provider does not exist or fails to respond.
    async fn execute_raw<Req: LlmRequest>(
        &self,
        provider: &ProviderName,
        request: Req,
    ) -> Result<ForwardedResponse, AppError> {
        let request_token = self.providers.read().await.get_provider_token(provider)?;

        self.client.execute_raw(request_token, request).await
    }
}
