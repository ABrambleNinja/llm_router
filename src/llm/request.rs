use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::*;

/// A chat completion request.
#[derive(Serialize, Deserialize)]
pub struct ChatCompletion {
    pub model: ModelName,

    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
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
