//! API key authentication.

use std::collections::HashMap;

use crate::{AdminError, Result};

/// Identity extracted from authentication.
#[derive(Debug, Clone)]
pub struct Identity {
    pub subject: String,
    pub roles: Vec<String>,
}

/// API key validator.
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
        self.keys.insert(key, Identity { subject, roles });
    }

    /// Validate an API key and return the identity.
    pub fn validate(&self, key: &str) -> Result<Identity> {
        self.keys
            .get(key)
            .cloned()
            .ok_or_else(|| AdminError::AuthFailed("Invalid API key".to_string()))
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
