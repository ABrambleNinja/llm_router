use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// An upstream API key token that can be used once.
#[derive(Serialize, Deserialize)]
pub struct UpstreamKey(String);

impl UpstreamKey {
    /// Gets the underlying key.
    pub(super) fn consume(self) -> String {
        self.0
    }

    /// (Private) clone function.
    fn clone(&self) -> Self {
        UpstreamKey(self.0.clone())
    }
}

// We manually implement Debug to avoid accidentally logging API keys
impl std::fmt::Debug for UpstreamKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ApiKey").field(&"(redacted)").finish()
    }
}

/// Store for API keys that supports some selection strategy.
pub trait UpstreamKeyStore: Serialize + DeserializeOwned {
    /// Returns an API key, according to the strategy.
    fn get(&self) -> UpstreamKey;
}

/// Strategy for selecting an API key.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "strategy")]
pub enum UpstreamKeyStrategy {
    OneKey(OneKeyStrategy),
    RoundRobin(RoundRobinStrategy),
}

impl UpstreamKeyStore for UpstreamKeyStrategy {
    fn get(&self) -> UpstreamKey {
        match self {
            UpstreamKeyStrategy::OneKey(only_one_key) => only_one_key.get(),
            UpstreamKeyStrategy::RoundRobin(round_robin) => round_robin.get(),
        }
    }
}

/// A round robin key strategy.
/// Each time a key is selected, switches to the next key in order.
#[derive(Debug, Serialize, Deserialize)]
pub struct RoundRobinStrategy {
    keys: Vec<UpstreamKey>,

    #[serde(default)]
    index: std::sync::atomic::AtomicUsize,
}

impl UpstreamKeyStore for RoundRobinStrategy {
    fn get(&self) -> UpstreamKey {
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
    key: UpstreamKey,
}

impl UpstreamKeyStore for OneKeyStrategy {
    fn get(&self) -> UpstreamKey {
        self.key.clone()
    }
}
