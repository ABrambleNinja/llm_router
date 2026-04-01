/// LLM request types.
pub mod request;

/// LLM response types.
pub mod response;

use nutype::nutype;
use serde::{Serialize, de::DeserializeOwned};

use crate::state::custom_models;

/// A trait for LLM requests.
/// Implementers of this trait will be serialized and called at the provided
/// endpoint and with the provided method.
pub trait LlmRequest: Serialize {
    fn get_endpoint() -> &'static str;

    fn get_method() -> http::Method;
}

/// An `LlmRequest` that has an associated return type that can be deserialized
/// from the response that the upstream server provides.
pub trait LlmRequestReturning: LlmRequest {
    type Returning: DeserializeOwned;
}

/// An upstream model name for an LLM.
#[nutype(derive(Debug, Display, Clone, Serialize, Deserialize))]
pub struct ModelName(String);

impl From<custom_models::ModelName> for ModelName {
    fn from(name: custom_models::ModelName) -> Self {
        Self::new(name.into_inner())
    }
}
