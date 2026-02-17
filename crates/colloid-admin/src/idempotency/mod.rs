//! Idempotency support for safe request retries.

use std::time::{Duration, Instant};

use colloid_core::JsonRpcResponse;
use dashmap::DashMap;

/// Configuration for idempotency store.
#[derive(Debug, Clone)]
pub struct IdempotencyConfig {
    /// Time-to-live for cached responses (default: 5 minutes)
    pub ttl: Duration,
    /// Maximum number of cached entries (default: 10000)
    pub max_entries: usize,
}

impl Default for IdempotencyConfig {
    fn default() -> Self {
        Self {
            ttl: Duration::from_secs(300), // 5 minutes
            max_entries: 10_000,
        }
    }
}

/// Cached result entry.
struct CachedResult {
    response: JsonRpcResponse,
    created_at: Instant,
}

/// Store for idempotent request handling.
///
/// Caches responses by idempotency key to enable safe retries.
pub struct IdempotencyStore {
    cache: DashMap<String, CachedResult>,
    config: IdempotencyConfig,
}

impl IdempotencyStore {
    pub fn new(config: IdempotencyConfig) -> Self {
        Self {
            cache: DashMap::new(),
            config,
        }
    }

    /// Get a cached response by idempotency key.
    ///
    /// Returns `Some(response)` if the key exists and hasn't expired.
    pub fn get(&self, key: &str) -> Option<JsonRpcResponse> {
        self.cache.get(key).and_then(|entry| {
            if entry.created_at.elapsed() < self.config.ttl {
                Some(entry.response.clone())
            } else {
                // Entry expired, will be cleaned up later
                None
            }
        })
    }

    /// Store a response with the given idempotency key.
    pub fn set(&self, key: String, response: JsonRpcResponse) {
        // Cleanup if we're at capacity
        if self.cache.len() >= self.config.max_entries {
            self.cleanup_expired();

            // If still at capacity after removing expired, evict oldest 10%
            if self.cache.len() >= self.config.max_entries {
                self.evict_oldest();
            }
        }

        self.cache.insert(
            key,
            CachedResult {
                response,
                created_at: Instant::now(),
            },
        );
    }

    /// Check if a key exists and is not expired.
    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Remove expired entries from the cache.
    pub fn cleanup_expired(&self) {
        self.cache
            .retain(|_, entry| entry.created_at.elapsed() < self.config.ttl);
    }

    /// Evict oldest 10% of entries when cache is full and no entries are expired.
    fn evict_oldest(&self) {
        let evict_count = (self.config.max_entries / 10).max(1);

        // Collect entries with their ages
        let mut entries: Vec<(String, Instant)> = self
            .cache
            .iter()
            .map(|entry| (entry.key().clone(), entry.value().created_at))
            .collect();

        // Sort by creation time (oldest first)
        entries.sort_by_key(|(_, created_at)| *created_at);

        // Remove the oldest entries
        for (key, _) in entries.into_iter().take(evict_count) {
            self.cache.remove(&key);
        }
    }

    /// Get the current number of cached entries.
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// Check if the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }

    /// Clear all cached entries.
    pub fn clear(&self) {
        self.cache.clear();
    }
}

impl Default for IdempotencyStore {
    fn default() -> Self {
        Self::new(IdempotencyConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use colloid_core::RequestId;

    fn make_response(id: i64) -> JsonRpcResponse {
        JsonRpcResponse::success(
            Some(RequestId::Number(id)),
            serde_json::json!({"result": "ok"}),
        )
    }

    #[test]
    fn test_store_and_retrieve() {
        let store = IdempotencyStore::default();

        let response = make_response(1);
        store.set("key1".to_string(), response.clone());

        let retrieved = store.get("key1");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_missing_key() {
        let store = IdempotencyStore::default();
        assert!(store.get("nonexistent").is_none());
    }

    #[test]
    fn test_expired_entry() {
        let store = IdempotencyStore::new(IdempotencyConfig {
            ttl: Duration::from_millis(10),
            ..Default::default()
        });

        store.set("key1".to_string(), make_response(1));

        // Wait for expiration
        std::thread::sleep(Duration::from_millis(20));

        assert!(store.get("key1").is_none());
    }

    #[test]
    fn test_contains() {
        let store = IdempotencyStore::default();

        assert!(!store.contains("key1"));

        store.set("key1".to_string(), make_response(1));

        assert!(store.contains("key1"));
    }

    #[test]
    fn test_cleanup_expired() {
        let store = IdempotencyStore::new(IdempotencyConfig {
            ttl: Duration::from_millis(10),
            ..Default::default()
        });

        store.set("key1".to_string(), make_response(1));
        store.set("key2".to_string(), make_response(2));

        assert_eq!(store.len(), 2);

        // Wait for expiration
        std::thread::sleep(Duration::from_millis(20));

        store.cleanup_expired();

        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_eviction_when_full() {
        let store = IdempotencyStore::new(IdempotencyConfig {
            ttl: Duration::from_secs(300), // Long TTL so nothing expires
            max_entries: 10,
        });

        // Fill to capacity
        for i in 0..10 {
            store.set(format!("key{}", i), make_response(i));
        }
        assert_eq!(store.len(), 10);

        // Adding one more should trigger eviction of oldest 10% (1 entry) + insert
        store.set("key_new".to_string(), make_response(99));
        // Should have evicted 1 oldest entry and added new one = 10
        assert!(store.len() <= 10);
        // The new key should be present
        assert!(store.get("key_new").is_some());
    }

    #[test]
    fn test_clear() {
        let store = IdempotencyStore::default();

        store.set("key1".to_string(), make_response(1));
        store.set("key2".to_string(), make_response(2));

        assert_eq!(store.len(), 2);

        store.clear();

        assert!(store.is_empty());
    }
}
