//! Connection pooling for remote MCP servers.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use dashmap::DashMap;

/// Configuration for connection pool.
#[derive(Debug, Clone)]
pub struct PoolConfig {
    /// Maximum connections per server.
    pub max_connections: usize,
    /// Minimum idle connections to maintain.
    pub min_idle: usize,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            max_connections: 10,
            min_idle: 1,
        }
    }
}

/// A connection pool for managing server connections.
#[derive(Clone)]
pub struct ConnectionPool {
    config: PoolConfig,
    active: Arc<DashMap<String, AtomicUsize>>,
}

impl ConnectionPool {
    /// Create a new connection pool.
    pub fn new(config: PoolConfig) -> Self {
        Self {
            config,
            active: Arc::new(DashMap::new()),
        }
    }

    /// Get the number of active connections for a server.
    pub fn active_connections(&self, server_id: &str) -> usize {
        self.active
            .get(server_id)
            .map(|v| v.load(Ordering::SeqCst))
            .unwrap_or(0)
    }

    /// Get the maximum connections allowed.
    pub fn max_connections(&self) -> usize {
        self.config.max_connections
    }

    /// Register a server in the pool.
    pub fn register(&self, server_id: &str) {
        self.active
            .entry(server_id.to_string())
            .or_insert_with(|| AtomicUsize::new(0));
    }

    /// Try to acquire a connection slot.
    pub fn try_acquire(&self, server_id: &str) -> Option<PoolGuard> {
        let entry = self.active.get(server_id)?;
        let current = entry.load(Ordering::SeqCst);
        if current < self.config.max_connections
            && entry
                .compare_exchange(current, current + 1, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        {
            Some(PoolGuard {
                server_id: server_id.to_string(),
                active: self.active.clone(),
            })
        } else {
            None
        }
    }
}

/// Guard that releases connection slot on drop.
pub struct PoolGuard {
    server_id: String,
    active: Arc<DashMap<String, AtomicUsize>>,
}

impl Drop for PoolGuard {
    fn drop(&mut self) {
        if let Some(entry) = self.active.get(&self.server_id) {
            entry.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pool_acquire_release() {
        let pool = ConnectionPool::new(PoolConfig {
            max_connections: 2,
            min_idle: 0,
        });

        pool.register("server1");

        let guard1 = pool.try_acquire("server1");
        assert!(guard1.is_some());
        assert_eq!(pool.active_connections("server1"), 1);

        let guard2 = pool.try_acquire("server1");
        assert!(guard2.is_some());
        assert_eq!(pool.active_connections("server1"), 2);

        // Max reached
        let guard3 = pool.try_acquire("server1");
        assert!(guard3.is_none());

        // Release one
        drop(guard1);
        assert_eq!(pool.active_connections("server1"), 1);

        // Can acquire again
        let guard4 = pool.try_acquire("server1");
        assert!(guard4.is_some());
    }
}
