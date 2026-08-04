use std::{collections::HashMap, sync::Arc};

use nutype::nutype;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::RwLock;
use url::Url;

use super::{
    Client,
    api_keys::*,
    custom_models::{self, CustomModelConfig, CustomModelData},
};
use crate::{
    error::AppError,
    json::UnstructuredData,
    llm::{self, ModelName as LlmModelName, request::ChatCompletionOverride, *},
    strategy::Strategy as _,
};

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

/// A wrapper around [`ProviderManagerInner`].
#[derive(Debug, Clone)]
pub struct ProviderManager(Arc<RwLock<ProviderManagerInner>>);

impl std::ops::Deref for ProviderManager {
    type Target = RwLock<ProviderManagerInner>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl ProviderManager {
    /// Builds a new `ProviderManager` from the given provider configurations.
    ///
    /// Needs a [`Client`] to load the models for each provider.
    ///
    /// # Errors
    ///
    /// Returns an error if any of the providers fail to respond, or respond
    /// with bad data.
    pub async fn from_configs(
        client: &Client,
        provider_configs: impl IntoIterator<Item = ProviderConfig>,
        model_configs: impl IntoIterator<Item = CustomModelConfig>,
    ) -> Result<Self, AppError> {
        use futures::TryStreamExt;

        let upstream_providers_fut: futures::stream::FuturesUnordered<_> = provider_configs
            .into_iter()
            .map(|config| async {
                let name = config.name;
                let details = config.provider;

                let provider = Provider::new(details, client)
                    .await
                    .map(|provider| (name.clone(), provider));

                if let Err(err) = provider.as_ref() {
                    eprintln!("error loading provider {name}: {err}");
                }

                provider
            })
            .collect();

        let upstream_providers = upstream_providers_fut.try_collect().await?;

        let custom_models = model_configs
            .into_iter()
            .map(|config| (config.name, config.data))
            .collect::<HashMap<_, _>>();

        let provider_manager = ProviderManagerInner {
            upstream_providers,
            custom_models,
        };

        Ok(Self(Arc::new(RwLock::new(provider_manager))))
    }
}

/// All providers in use, plus custom models.
#[derive(Debug)]
pub struct ProviderManagerInner {
    upstream_providers: HashMap<ProviderName, Provider>,
    custom_models: HashMap<custom_models::ModelName, CustomModelData>,
}

impl ProviderManagerInner {
    /// Returns a list of all models available from all providers, as well as
    /// any custom models.
    pub fn get_models(&self) -> response::ModelList {
        let upstream_models =
            self.upstream_providers
                .iter()
                .flat_map(|(provider_name, provider)| {
                    provider
                        .models
                        .iter()
                        .map(|m| response::Model {
                            id: LlmModelName::new(format!("{}/{}", provider_name, m.id)),
                        })
                        .collect::<Vec<_>>()
                });

        let models = self.custom_models.keys().map(|name| response::Model {
            id: LlmModelName::new(name.to_owned().into_inner()),
        });

        upstream_models.chain(models).collect()
    }

    /// Gets the [`ModelContext`] from a [`RequestModelName`].
    pub(super) fn get_model_context(
        &self,
        model_name: RequestModelName,
    ) -> Result<ModelContext, AppError> {
        let context = match model_name {
            RequestModelName::UpstreamModel(provider_name, model_name) => {
                ModelContext::from_provider_and_model(provider_name, model_name)
            }
            RequestModelName::CustomModel(model_name) => {
                let data = self
                    .custom_models
                    .get(&model_name)
                    .ok_or(AppError::CustomModelNotFound)?;

                let custom_models::CustomModelProviderData {
                    provider_name,
                    overrides,
                } = data.providers.get().to_owned();

                let upstream_name = LlmModelName::from(model_name);

                ModelContext::from_provider_and_overrides(provider_name, overrides, upstream_name)
            }
        };

        Ok(context)
    }

    /// Retrieves a token to use the provider if the provider exists.
    pub(super) fn get_provider_token(
        &self,
        provider: &ProviderName,
    ) -> Result<ProviderRequestToken, AppError> {
        self.upstream_providers
            .get(provider)
            .ok_or(AppError::ProviderNotFound)
            .map(|p| p.details.get_request_token())
    }

    /// Refreshes the list of models for all providers.
    ///
    /// # Errors
    ///
    /// Returns an error if any of the providers fail to respond, or respond
    /// with bad data.
    pub(super) async fn refresh_models(&mut self, client: &Client) -> Result<(), AppError> {
        for provider in self.upstream_providers.values_mut() {
            provider.refresh_models(client).await?;
        }

        Ok(())
    }
}

/// A request token for a provider, containing the base URL and an API key token.
pub struct ProviderRequestToken {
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

    /// Refreshes the list of models provided by this provider.
    async fn refresh_models(&mut self, client: &Client) -> Result<(), AppError> {
        let values = self.details.load_models(client).await?;
        self.models = values;

        Ok(())
    }
}

/// The context of a model, including the provider name, model name, and
/// (possibly) overrides.
pub(super) struct ModelContext {
    pub provider_name: ProviderName,
    pub model_name: llm::ModelName,
    pub overrides: UnstructuredData,
}

impl ModelContext {
    /// A model context with a provider name and model name (no overrides).
    pub fn from_provider_and_model(
        provider_name: ProviderName,
        model_name: llm::ModelName,
    ) -> Self {
        Self {
            provider_name,
            model_name,
            overrides: UnstructuredData::default(),
        }
    }

    /// A model context with a provider name and overrides. This constructor
    /// tries to get the model name from the `RequestDataOverride`, and if it
    /// did not contain one, it falls back to `fallback_model_name`.
    pub fn from_provider_and_overrides(
        provider_name: ProviderName,
        overrides: ChatCompletionOverride,
        fallback_model_name: llm::ModelName,
    ) -> Self {
        let ChatCompletionOverride { model, data } = overrides;
        let model_name = model.unwrap_or(fallback_model_name);

        Self {
            provider_name,
            model_name,
            overrides: data,
        }
    }
}

/// Model names for requests to the proxy server, either of the form
/// `provider/model/name` (`UpstreamModel`), or simply `model_name`
/// (`CustomModel`).
///
/// The variants are distinguished based off of the presence of slashes.
#[derive(Deserialize)]
#[serde(try_from = "String")]
pub enum RequestModelName {
    /// A fully qualified model (provider and model). The model name here can
    /// (but is not required to) have slashes.
    ///
    /// Example: `openrouter/deepseek/deepseek-v3.2` has `openrouter` as its
    /// `ProviderName`, and `deepseek/deepseek-v3.2` as its model name.
    UpstreamModel(ProviderName, llm::ModelName),

    /// A custom model name. This model name cannot have slashes.
    CustomModel(custom_models::ModelName),
}

impl TryFrom<String> for RequestModelName {
    type Error = RequestModelNameError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if let Some((provider, model)) = value.split_once('/') {
            let provider = ProviderName::try_new(provider)?;
            let model = llm::ModelName::new(model.to_owned());
            Ok(RequestModelName::UpstreamModel(provider, model))
        } else {
            let model = custom_models::ModelName::try_new(value)?;

            Ok(RequestModelName::CustomModel(model))
        }
    }
}

/// Represents an error parsing the `RequestModelName` from a `String`.
#[derive(Debug, Error)]
pub enum RequestModelNameError {
    /// The `RequestModelName` contained a slash but the content before the
    /// slash was not a valid provider name.
    #[error("invalid provider name: {0}")]
    ProviderNameError(#[from] ProviderNameError),

    /// The `RequestModelName` did not contain a slash but was not a legal
    /// custom model name.
    #[error("invalid model name: {0}")]
    CustomModelNameError(#[from] custom_models::ModelNameError),
}
