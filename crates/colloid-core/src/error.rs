//! Error types for Colloid core.

use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Session not found: {0}")]
    SessionNotFound(String),

    #[error("Server not found: {0}")]
    ServerNotFound(String),

    #[error("Invalid tool name: {0}")]
    InvalidToolName(String),

    #[error("Method not found: {0}")]
    MethodNotFound(String),

    #[error("Missing required params")]
    MissingParams,

    #[error("Request timeout after {0:?}")]
    Timeout(Duration),

    #[error("Circuit breaker open: {0}")]
    CircuitOpen(String),

    #[error("Transport error: {0}")]
    Transport(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("Workflow error: {0}")]
    WorkflowError(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = CoreError::SessionNotFound("abc123".to_string());
        assert_eq!(err.to_string(), "Session not found: abc123");
    }
}
