use serde::{Deserialize, Serialize};

/// Store for API keys that supports some selection strategy.
pub trait Strategy<T> {
    /// Returns an entry, according to the strategy.
    fn get(&self) -> &T;
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "strategy")]
pub enum AllStrategies<T> {
    RoundRobin(RoundRobin<T>),
    OneEntry(OneEntry<T>),
}

impl<T> Strategy<T> for AllStrategies<T> {
    fn get(&self) -> &T {
        match self {
            AllStrategies::RoundRobin(inner) => inner.get(),
            AllStrategies::OneEntry(inner) => inner.get(),
        }
    }
}

/// A round robin strategy.
/// Each time an entry is selected, switches to the next in order.
#[derive(Debug, Serialize, Deserialize)]
pub struct RoundRobin<T> {
    entries: Vec<T>,

    #[serde(default)]
    index: std::sync::atomic::AtomicUsize,
}

impl<T> Strategy<T> for RoundRobin<T> {
    fn get(&self) -> &T {
        let index = self
            .index
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            % self.entries.len();

        &self.entries[index]
    }
}

/// A strategy for just one entry.
/// Always returns the same entry.
#[derive(Debug, Serialize, Deserialize)]
pub struct OneEntry<T> {
    entry: T,
}

impl<T> Strategy<T> for OneEntry<T> {
    fn get(&self) -> &T {
        &self.entry
    }
}
