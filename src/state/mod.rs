/// The client for upstream requests.
pub mod client;

/// The provider manager for handling LLM providers.
pub mod provider;

/// Upstream API key management.
pub mod api_keys;

use std::sync::Arc;

use axum::response::{IntoResponse, Response};
use tokio::sync::RwLock;

use crate::{error::AppError, llm::LlmRequest};
use client::Client;
use provider::*;

/// The application state, holding the client and provider manager.
#[derive(Clone)]
pub struct AppState {
    pub client: Client,
    pub providers: Arc<RwLock<ProviderManager>>,
}

impl AppState {
    /// Creates a new `AppState` with the given client and provider manager.
    pub fn new(client: Client, provider_data: ProviderManager) -> Self {
        let provider_data = Arc::new(RwLock::new(provider_data));

        Self {
            client,
            providers: provider_data,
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
        let request_token = self
            .providers
            .read()
            .await
            .get_provider_for_request(provider)?;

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
        self.providers
            .write()
            .await
            .update_models(&self.client)
            .await
    }
}
