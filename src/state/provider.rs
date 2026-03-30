use std::{collections::HashMap, sync::Arc};

use nutype::nutype;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::RwLock;
use url::Url;

use super::{Client, api_keys::*};
use crate::{error::AppError, llm::*};

/// A provider name.
#[nutype(
    sanitize(trim, lowercase),
    validate(not_empty, regex = "^[a-z0-9-_]+$"),
    derive(Debug, Display, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)
)]
pub struct ProviderName(String);

/// Represents the configuration for a provider as it would be found in the
/// providers file.
#[derive(Debug, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// The provider's name.
    name: ProviderName,

    /// The provider's details.
    #[serde(flatten)]
    provider: ProviderDetails,
}

/// Represents the details of a provider.
#[derive(Debug, Serialize, Deserialize)]
struct ProviderDetails {
    /// The base URL for the upstream provider. Should end in `/`, e.g.
    /// <https://openrouter.ai/api/v1/>
    base_url: Url,

    /// The API keys and associated strategy for choosing which key to use.
    api_keys: UpstreamKeyStrategy,
}

impl ProviderDetails {
    /// Gets a request token for the provider.
    fn get_request_token(&self) -> ProviderRequestToken {
        ProviderRequestToken {
            base_url: self.base_url.clone(),
            api_key: self.api_keys.get(),
        }
    }

    /// Retrieves the list of models from the provider via its API.
    /// Called once on startup, and possibly throughout operation.
    async fn load_models(&self, client: &Client) -> Result<Vec<response::Model>, AppError> {
        let list_models = request::ListModels {};

        let request_token = self.get_request_token();

        let res = client.execute(request_token, list_models).await?;

        Ok(res.data)
    }
}

/// All providers in use.
#[derive(Debug, Clone)]
pub struct ProviderManager(Arc<RwLock<ProviderManagerInner>>);

impl ProviderManager {
    /// Builds a new `ProviderManager` from the given provider configurations.
    ///
    /// Needs a [`Client`] to load the models for each provider.
    ///
    /// # Errors
    ///
    /// Returns an error if any of the providers fail to respond, or respond
    /// with bad data.
    pub async fn from_provider_configs(
        client: &Client,
        configs: impl IntoIterator<Item = ProviderConfig>,
    ) -> Result<Self, AppError> {
        use futures::TryStreamExt;

        let providers_fut: futures::stream::FuturesUnordered<_> = configs
            .into_iter()
            .map(|config| async {
                let name = config.name;
                let details = config.provider;

                Provider::new(details, client)
                    .await
                    .map(|provider| (name, provider))
            })
            .collect();

        let providers = providers_fut.try_collect().await?;

        let provider_manager = ProviderManagerInner { providers };

        Ok(Self(Arc::new(RwLock::new(provider_manager))))
    }

    /// Returns a list of all models available from all providers.
    pub async fn get_models(&self) -> response::ModelList {
        self.0.read().await.get_models()
    }

    /// Retrieves a token to use the provider if the provider exists.
    pub(super) async fn get_provider_for_request(
        &self,
        provider: &ProviderName,
    ) -> Result<ProviderRequestToken, AppError> {
        self.0.read().await.get_provider_for_request(provider)
    }

    /// Updates the list of models for all providers.
    ///
    /// # Errors
    ///
    /// Returns an error if any of the providers fail to respond, or respond
    /// with bad data.
    pub(super) async fn update_models(&self, client: &Client) -> Result<(), AppError> {
        self.0.write().await.update_models(client).await
    }
}

#[derive(Debug)]
struct ProviderManagerInner {
    providers: HashMap<ProviderName, Provider>,
}

impl ProviderManagerInner {
    fn get_models(&self) -> response::ModelList {
        self.providers
            .iter()
            .flat_map(|(provider_name, provider)| {
                provider
                    .models
                    .iter()
                    .map(|m| response::Model {
                        id: ModelName::new(format!("{}/{}", provider_name, m.id)),
                        created: m.created,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn get_provider_for_request(
        &self,
        provider: &ProviderName,
    ) -> Result<ProviderRequestToken, AppError> {
        self.providers
            .get(provider)
            .ok_or(AppError::ProviderNotFound)
            .map(|p| p.details.get_request_token())
    }

    async fn update_models(&mut self, client: &Client) -> Result<(), AppError> {
        for provider in self.providers.values_mut() {
            provider.update_models(client).await?;
        }

        Ok(())
    }
}

/// A request token for a provider, containing the base URL and an API key token.
pub(super) struct ProviderRequestToken {
    pub base_url: Url,
    pub api_key: UpstreamKey,
}

/// A provider, with its details and cached list of models.
#[derive(Debug)]
struct Provider {
    details: ProviderDetails,
    models: Vec<response::Model>,
}

impl Provider {
    /// Creates a new provider with the given details and client.
    /// Retrieves the list of models from the API endpoint.
    async fn new(details: ProviderDetails, client: &Client) -> Result<Self, AppError> {
        let models = details.load_models(client).await?;

        Ok(Self { details, models })
    }

    /// Updates the list of models provided by this provider.
    async fn update_models(&mut self, client: &Client) -> Result<(), AppError> {
        let values = self.details.load_models(client).await?;
        self.models = values;

        Ok(())
    }
}

/// A provider and model name of the format `provider/upstream/model/name`.
/// Note that `model_name` can (but is not required to) have slashes.
///
/// For example, `provider/upstream/model/name` has `provider` as its provider,
/// and `upstream/model/name` as its model name.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct ProviderAndModelName {
    /// The provider name.
    pub provider: ProviderName,

    /// The (upstream) model name, possibly containing slashes.
    pub model: ModelName,
}

impl std::fmt::Display for ProviderAndModelName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&format!("{}/{}", self.provider, self.model))
    }
}

#[derive(Debug, Clone, Error)]
pub enum ProviderAndModelNameError {
    /// Must have a slash to separate the provider and model names.
    #[error("missing slash")]
    MissingSlash,

    /// The provider name must be legal.
    #[error("invalid provider name: {0}")]
    InvalidProviderName(#[from] ProviderNameError),
}

impl TryFrom<String> for ProviderAndModelName {
    type Error = ProviderAndModelNameError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let (provider, model) = value
            .split_once('/')
            .ok_or(ProviderAndModelNameError::MissingSlash)?;

        let provider = ProviderName::try_new(provider)?;
        let model = ModelName::new(model.to_owned());

        Ok(Self { provider, model })
    }
}
