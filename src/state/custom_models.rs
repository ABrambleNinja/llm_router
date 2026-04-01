use nutype::nutype;
use serde::{Deserialize, Serialize};

use crate::{llm, strategy::AllStrategies};

use super::provider::ProviderName;

/// A custom model name. Must match `/^[a-z0-9-_]+$/`.
#[nutype(
    sanitize(trim, lowercase),
    validate(not_empty, regex = "^[a-z0-9-_]+$"),
    derive(Debug, Display, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)
)]
pub struct ModelName(String);

/// Configuration for a custom model.
#[derive(Debug, Serialize, Deserialize)]
pub struct CustomModelConfig {
    pub name: ModelName,

    #[serde(flatten)]
    pub data: CustomModelData,
}

/// A collection of custom model providers, as well as the strategy for how to
/// choose which one to use.
#[derive(Debug, Serialize, Deserialize)]
pub struct CustomModelData {
    pub providers: AllStrategies<CustomModelProviderData>,
}

/// Data for a custom model, including provider-specific overrides.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomModelProviderData {
    pub(super) provider_name: ProviderName,
    #[serde(default)]
    pub(super) overrides: llm::request::ChatCompletionOverride,
}
