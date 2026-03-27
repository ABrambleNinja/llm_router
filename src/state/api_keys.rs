use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// A token representing an API key that can be used once.
#[derive(Serialize, Deserialize)]
pub struct ApiKey(String);

impl ApiKey {
    /// Gets the underlying key.
    pub(super) fn consume(self) -> String {
        self.0
    }

    /// (Private) clone function.
    fn clone(&self) -> Self {
        ApiKey(self.0.clone())
    }
}

// We manually implement Debug to avoid accidentally logging API keys
impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ApiKey").field(&"(redacted)").finish()
    }
}

/// Store for API keys that supports some selection strategy.
pub trait ApiKeyStore: Serialize + DeserializeOwned {
    /// Returns an API key, according to the strategy.
    fn get(&self) -> ApiKey;
}

/// Strategy for selecting an API key.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "strategy")]
pub enum ApiKeyStrategy {
    OneKey(OneKeyStrategy),
    RoundRobin(RoundRobinStrategy),
}

impl ApiKeyStore for ApiKeyStrategy {
    fn get(&self) -> ApiKey {
        match self {
            ApiKeyStrategy::OneKey(only_one_key) => only_one_key.get(),
            ApiKeyStrategy::RoundRobin(round_robin) => round_robin.get(),
        }
    }
}

/// A round robin key strategy.
/// Each time a key is selected, switches to the next key in order.
#[derive(Debug, Serialize, Deserialize)]
pub struct RoundRobinStrategy {
    keys: Vec<ApiKey>,

    #[serde(default)]
    index: std::sync::atomic::AtomicUsize,
}

impl ApiKeyStore for RoundRobinStrategy {
    fn get(&self) -> ApiKey {
        let index = self
            .index
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            % self.keys.len();

        self.keys[index].clone()
    }
}

/// A strategy for just one API key.
/// Always returns the same key.
#[derive(Debug, Serialize, Deserialize)]
pub struct OneKeyStrategy {
    key: ApiKey,
}

impl ApiKeyStore for OneKeyStrategy {
    fn get(&self) -> ApiKey {
        self.key.clone()
    }
}
