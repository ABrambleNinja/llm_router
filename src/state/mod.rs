/// The client for upstream requests.
pub mod client;

/// The provider manager for handling LLM providers.
pub mod provider;

/// Upstream API key management.
pub mod api_keys;

use axum::{
    extract::FromRef,
    response::{IntoResponse, Response},
};

use crate::{auth::ApiKeyStore, error::AppError, llm::LlmRequest};
use client::Client;
use provider::*;

/// The application state, holding the client and provider manager.
#[derive(Clone)]
pub struct AppState {
    client: Client,
    providers: ProviderManager,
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

    /// Executes an LLM request, returning the raw HTTP response.
    ///
    /// # Errors
    ///
    /// Returns an error if the provider does not exist or fails to respond.
    pub async fn execute_raw<Req: LlmRequest>(
        &self,
        provider: &ProviderName,
        request: Req,
    ) -> Result<Response, AppError> {
        let request_token = self.providers.get_provider_for_request(provider).await?;

        self.client
            .execute_raw(request_token, request)
            .await
            .map(IntoResponse::into_response)
    }

    /// Refreshes the models for all providers.
    ///
    /// # Errors
    ///
    /// Returns an error if any of the providers fail to respond, or respond
    /// with bad data.
    pub async fn refresh_models(&self) -> Result<(), AppError> {
        self.providers.update_models(&self.client).await
    }
}
