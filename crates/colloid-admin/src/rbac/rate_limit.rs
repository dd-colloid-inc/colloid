//! Token bucket rate limiter.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Rate limiter configuration.
#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    pub requests_per_minute: u32,
    pub burst: u32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests_per_minute: 60,
            burst: 10,
        }
    }
}

struct Bucket {
    tokens: f64,
    last_update: Instant,
}

/// Token bucket rate limiter.
pub struct RateLimiter {
    config: RateLimitConfig,
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl RateLimiter {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            config,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Check if request is allowed for the given key.
    pub fn check(&self, key: &str) -> bool {
        let mut buckets = match self.buckets.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let now = Instant::now();
        let rate = self.config.requests_per_minute as f64 / 60.0;

        let bucket = buckets.entry(key.to_string()).or_insert(Bucket {
            tokens: self.config.burst as f64,
            last_update: now,
        });

        // Refill tokens
        let elapsed = now.duration_since(bucket.last_update).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * rate).min(self.config.burst as f64);
        bucket.last_update = now;

        // Check and consume
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Get time until next token is available.
    pub fn retry_after(&self, key: &str) -> Duration {
        let buckets = match self.buckets.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let rate = self.config.requests_per_minute as f64 / 60.0;

        if let Some(bucket) = buckets.get(key) {
            if bucket.tokens < 1.0 {
                let needed = 1.0 - bucket.tokens;
                return Duration::from_secs_f64(needed / rate);
            }
        }
        Duration::ZERO
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new(RateLimitConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter_allows_burst() {
        let limiter = RateLimiter::new(RateLimitConfig {
            requests_per_minute: 60,
            burst: 3,
        });

        assert!(limiter.check("user1"));
        assert!(limiter.check("user1"));
        assert!(limiter.check("user1"));
        assert!(!limiter.check("user1")); // Burst exhausted
    }

    #[test]
    fn test_rate_limiter_separate_users() {
        let limiter = RateLimiter::new(RateLimitConfig {
            requests_per_minute: 60,
            burst: 1,
        });

        assert!(limiter.check("user1"));
        assert!(!limiter.check("user1"));
        assert!(limiter.check("user2")); // Different user
    }
}
