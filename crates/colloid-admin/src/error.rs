//! Error types for Colloid admin.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AdminError {
    #[error("Authentication failed: {0}")]
    AuthFailed(String),

    #[error("Authorization denied: {0}")]
    AuthzDenied(String),

    #[error("Rate limit exceeded")]
    RateLimited,

    #[error("Core error: {0}")]
    Core(#[from] colloid_core::CoreError),
}

pub type Result<T> = std::result::Result<T, AdminError>;
