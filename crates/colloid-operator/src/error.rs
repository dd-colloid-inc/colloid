//! Error types for the Colloid operator.

use thiserror::Error;

/// Operator errors.
#[derive(Debug, Error)]
pub enum Error {
    /// Kubernetes API error.
    #[error("Kubernetes error: {0}")]
    Kube(#[from] kube::Error),

    /// Invalid configuration.
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    /// Resource not found.
    #[error("Resource not found: {0}")]
    NotFound(String),

    /// Reconciliation error.
    #[error("Reconciliation error: {0}")]
    Reconciliation(String),

    /// Health check failed.
    #[error("Health check failed: {0}")]
    HealthCheck(String),

    /// Serialization error.
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// IO error.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Result type for operator operations.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let error = Error::InvalidConfig("missing field".to_string());
        assert!(error.to_string().contains("missing field"));
    }

    #[test]
    fn test_error_not_found() {
        let error = Error::NotFound("my-server".to_string());
        assert!(error.to_string().contains("my-server"));
    }
}
