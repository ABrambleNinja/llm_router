use serde::{Deserialize, Serialize};

use super::*;

/// A list of models, as returned from the list models endpoint of the upstream.
#[derive(Debug, Serialize, Deserialize)]
pub struct ModelList {
    pub data: Vec<Model>,
}

impl FromIterator<Model> for ModelList {
    fn from_iter<T: IntoIterator<Item = Model>>(iter: T) -> Self {
        Self {
            data: iter.into_iter().collect(),
        }
    }
}

/// A model in the context of a `ModelList`, returned from upstream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: ModelName,
    pub created: usize,
}
