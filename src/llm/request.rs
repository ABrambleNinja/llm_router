use std::collections::HashMap;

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

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnstructuredData(HashMap<String, serde_json::Value>);

impl UnstructuredData {
    pub fn merge(&mut self, other: UnstructuredData) {
        use std::collections::hash_map::Entry;

        for (new_key, new_value) in other.0 {
            match self.0.entry(new_key) {
                Entry::Occupied(mut occupied) => {
                    json_utils::merge(occupied.get_mut(), new_value);
                }
                Entry::Vacant(vacant) => {
                    vacant.insert(new_value);
                }
            }
        }
    }
}

mod json_utils {
    use serde_json::value::Value;

    /// Merges left and right, prioritizing right.
    pub fn merge(left: &mut Value, right: Value) {
        match (left, right) {
            (Value::Object(obj1), Value::Object(obj2)) => {
                for (k, v) in obj2 {
                    if v.is_null() {
                        obj1.remove(&k);
                    } else {
                        merge(obj1.entry(k).or_insert(Value::Null), v);
                    }
                }
            }
            (left, right) => {
                *left = right;
            }
        }
    }
}
