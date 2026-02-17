//! API key authentication.

use std::collections::HashMap;

use subtle::ConstantTimeEq;

use crate::{AdminError, Result};

/// Identity extracted from authentication.
#[derive(Debug, Clone)]
pub struct Identity {
    pub subject: String,
    pub roles: Vec<String>,
    /// Authentication method used (e.g., "api_key", "jwt", "oauth2").
    /// Used to namespace rate limiter buckets per auth method.
    pub auth_method: String,
}

/// API key validator.
///
/// Uses constant-time comparison to prevent timing attacks.
pub struct ApiKeyValidator {
    keys: HashMap<String, Identity>,
}

impl ApiKeyValidator {
    pub fn new() -> Self {
        Self {
            keys: HashMap::new(),
        }
    }

    /// Add a valid API key.
    pub fn add_key(&mut self, key: String, subject: String, roles: Vec<String>) {
        self.keys.insert(
            key,
            Identity {
                subject,
                roles,
                auth_method: "api_key".to_string(),
            },
        );
    }

    /// Validate an API key and return the identity.
    ///
    /// Uses constant-time comparison to prevent timing attacks.
    /// All stored keys are compared regardless of match to ensure
    /// consistent timing.
    pub fn validate(&self, key: &str) -> Result<Identity> {
        let key_bytes = key.as_bytes();
        let mut matched_identity: Option<Identity> = None;

        // Compare against all keys in constant time to prevent timing attacks
        for (stored_key, identity) in &self.keys {
            let stored_bytes = stored_key.as_bytes();

            // Only compare if lengths match (length itself leaks some info,
            // but this is acceptable for API keys as they should be fixed length)
            if stored_bytes.len() == key_bytes.len() && stored_bytes.ct_eq(key_bytes).into() {
                matched_identity = Some(identity.clone());
            }
        }

        matched_identity.ok_or_else(|| AdminError::AuthFailed("Invalid API key".to_string()))
    }
}

impl Default for ApiKeyValidator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_key_validation() {
        let mut validator = ApiKeyValidator::new();
        validator.add_key(
            "test-key".to_string(),
            "user@example.com".to_string(),
            vec!["admin".to_string()],
        );

        let identity = validator.validate("test-key").unwrap();
        assert_eq!(identity.subject, "user@example.com");

        assert!(validator.validate("invalid").is_err());
    }
}
