use crate::json::UnstructuredData;

use serde::{Deserialize, Serialize};

use super::*;

/// A chat completion request.
#[derive(Serialize, Deserialize)]
pub struct ChatCompletion {
    pub model: ModelName,

    #[serde(flatten)]
    pub data: UnstructuredData,
}

impl ChatCompletion {
    pub fn new(model: ModelName, data: UnstructuredData) -> Self {
        Self { model, data }
    }

    #[must_use]
    pub fn with_overrides(mut self, overrides: UnstructuredData) -> Self {
        self.data.merge(overrides);
        self
    }
}

impl LlmRequest for ChatCompletion {
    fn get_endpoint() -> &'static str {
        "chat/completions"
    }

    fn get_method() -> http::Method {
        http::Method::POST
    }
}

/// A list models request.
#[derive(Serialize, Deserialize)]
pub struct ListModels {}

impl LlmRequest for ListModels {
    fn get_endpoint() -> &'static str {
        "models"
    }

    fn get_method() -> http::Method {
        http::Method::GET
    }
}

impl LlmRequestReturning for ListModels {
    type Returning = response::ModelList;
}

/// Overrides for a request.
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct ChatCompletionOverride {
    // We factor this out explicitly because ChatCompletion has a separate model
    // parameter.
    pub model: Option<ModelName>,
    #[serde(flatten)]
    pub data: UnstructuredData,
}
