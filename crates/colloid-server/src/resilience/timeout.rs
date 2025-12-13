//! Request timeout handling.

use std::future::Future;
use std::time::Duration;

use crate::error::{Result, ServerError};

/// Configuration for timeouts.
#[derive(Debug, Clone)]
pub struct TimeoutConfig {
    /// Timeout for tool calls.
    pub tool_call: Duration,
    /// Timeout for server initialization.
    pub initialize: Duration,
    /// Timeout for health checks.
    pub health_check: Duration,
}

impl Default for TimeoutConfig {
    fn default() -> Self {
        Self {
            tool_call: Duration::from_secs(30),
            initialize: Duration::from_secs(10),
            health_check: Duration::from_secs(5),
        }
    }
}

/// Execute an operation with a timeout.
pub async fn with_timeout<T, F>(duration: Duration, operation: F) -> Result<T>
where
    F: Future<Output = Result<T>>,
{
    tokio::time::timeout(duration, operation)
        .await
        .map_err(|_| ServerError::Timeout(duration))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_timeout_succeeds() {
        let result = with_timeout(Duration::from_secs(1), async { Ok(42) }).await;
        assert_eq!(result.unwrap(), 42);
    }

    #[tokio::test]
    async fn test_timeout_expires() {
        let result: Result<i32> = with_timeout(Duration::from_millis(10), async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok(42)
        })
        .await;

        assert!(matches!(result, Err(ServerError::Timeout(_))));
    }
}
