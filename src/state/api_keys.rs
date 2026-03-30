use serde::{Deserialize, Serialize};

use crate::strategy::*;

/// An upstream API key token that can be used once.
#[derive(Serialize, Deserialize)]
pub struct UpstreamKey(String);

impl UpstreamKey {
    /// Gets the underlying key.
    pub(super) fn consume(self) -> String {
        self.0
    }

    /// (Private) `to_owned` function.
    fn to_owned(&self) -> Self {
        UpstreamKey(self.0.clone())
    }
}

// We manually implement Debug to avoid accidentally logging full API keys
impl std::fmt::Debug for UpstreamKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let redaction = if self.0.len() > 6 {
            let (beginning, middle_end) = self.0.split_at(2);
            let (_middle, end) = middle_end.split_at(middle_end.len() - 2);
            format!("{beginning}...{end}")
        } else {
            "(too short to display)".to_owned()
        };

        f.debug_tuple("UpstreamKey").field(&redaction).finish()
    }
}

/// Strategy for selecting an API key.
#[derive(Debug, Serialize, Deserialize)]
pub struct UpstreamKeyStrategy(AllStrategies<UpstreamKey>);

impl UpstreamKeyStrategy {
    pub fn get(&self) -> UpstreamKey {
        self.0.get().to_owned()
    }
}
