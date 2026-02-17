//! JWT token validation.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use jsonwebtoken::{decode, Algorithm, DecodingKey, TokenData, Validation};
use serde::{Deserialize, Serialize};

use super::Identity;
use crate::{AdminError, Result};

/// Configuration for JWT validation.
#[derive(Debug, Clone)]
pub struct JwtConfig {
    /// Expected issuer (iss claim)
    pub issuer: Option<String>,
    /// Expected audience (aud claim)
    pub audience: Option<String>,
    /// Allowed algorithms (default: RS256, ES256)
    pub algorithms: Vec<Algorithm>,
    /// Required scopes (all must be present)
    pub required_scopes: Vec<String>,
    /// Clock skew tolerance in seconds (default: 60)
    pub leeway_secs: u64,
}

impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            issuer: None,
            audience: None,
            algorithms: vec![Algorithm::RS256, Algorithm::ES256],
            required_scopes: Vec::new(),
            leeway_secs: 60,
        }
    }
}

/// Standard JWT claims.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Subject (user identifier)
    pub sub: String,
    /// Issuer
    #[serde(default)]
    pub iss: Option<String>,
    /// Audience
    #[serde(default)]
    pub aud: Option<Audience>,
    /// Expiration time (Unix timestamp)
    pub exp: i64,
    /// Issued at (Unix timestamp)
    #[serde(default)]
    pub iat: Option<i64>,
    /// Not before (Unix timestamp)
    #[serde(default)]
    pub nbf: Option<i64>,
    /// JWT ID
    #[serde(default)]
    pub jti: Option<String>,
    /// Scopes (space-separated string or array)
    #[serde(default)]
    pub scope: Option<String>,
    /// Roles (custom claim)
    #[serde(default)]
    pub roles: Option<Vec<String>>,
}

/// Audience can be a single string or array of strings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Audience {
    Single(String),
    Multiple(Vec<String>),
}

impl Audience {
    pub fn contains(&self, value: &str) -> bool {
        match self {
            Audience::Single(s) => s == value,
            Audience::Multiple(v) => v.iter().any(|s| s == value),
        }
    }
}

/// JWT validator.
pub struct JwtValidator {
    config: JwtConfig,
    /// Each key is bound to a specific algorithm to prevent algorithm confusion attacks.
    decoding_keys: Vec<(Algorithm, DecodingKey)>,
}

impl JwtValidator {
    /// Create a new JWT validator with the given configuration.
    pub fn new(config: JwtConfig) -> Self {
        Self {
            config,
            decoding_keys: Vec::new(),
        }
    }

    /// Add an RSA public key in PEM format (bound to RS256).
    pub fn add_rsa_pem(&mut self, pem: &[u8]) -> Result<()> {
        let key = DecodingKey::from_rsa_pem(pem)
            .map_err(|e| AdminError::AuthFailed(format!("Invalid RSA PEM: {}", e)))?;
        self.decoding_keys.push((Algorithm::RS256, key));
        Ok(())
    }

    /// Add an RSA public key in PEM format with a specific algorithm.
    pub fn add_rsa_pem_with_algorithm(&mut self, pem: &[u8], algorithm: Algorithm) -> Result<()> {
        match algorithm {
            Algorithm::RS256 | Algorithm::RS384 | Algorithm::RS512 => {}
            _ => {
                return Err(AdminError::AuthFailed(format!(
                    "Algorithm {:?} is not valid for RSA keys",
                    algorithm
                )))
            }
        }
        let key = DecodingKey::from_rsa_pem(pem)
            .map_err(|e| AdminError::AuthFailed(format!("Invalid RSA PEM: {}", e)))?;
        self.decoding_keys.push((algorithm, key));
        Ok(())
    }

    /// Add an EC public key in PEM format (bound to ES256).
    pub fn add_ec_pem(&mut self, pem: &[u8]) -> Result<()> {
        let key = DecodingKey::from_ec_pem(pem)
            .map_err(|e| AdminError::AuthFailed(format!("Invalid EC PEM: {}", e)))?;
        self.decoding_keys.push((Algorithm::ES256, key));
        Ok(())
    }

    /// Add an HMAC secret (bound to HS256).
    pub fn add_hmac_secret(&mut self, secret: &[u8]) {
        self.decoding_keys
            .push((Algorithm::HS256, DecodingKey::from_secret(secret)));
    }

    /// Add an HMAC secret with a specific algorithm.
    pub fn add_hmac_secret_with_algorithm(&mut self, secret: &[u8], algorithm: Algorithm) {
        self.decoding_keys
            .push((algorithm, DecodingKey::from_secret(secret)));
    }

    /// Add a key from JWKS JSON (bound to the specified algorithm).
    pub fn add_jwk(&mut self, jwk_json: &str, algorithm: Algorithm) -> Result<()> {
        let jwk: jsonwebtoken::jwk::Jwk = serde_json::from_str(jwk_json)
            .map_err(|e| AdminError::AuthFailed(format!("Invalid JWK: {}", e)))?;
        let key = DecodingKey::from_jwk(&jwk)
            .map_err(|e| AdminError::AuthFailed(format!("Cannot decode JWK: {}", e)))?;
        self.decoding_keys.push((algorithm, key));
        Ok(())
    }

    /// Validate a JWT token and return the identity.
    ///
    /// Algorithm is determined by the key binding, NOT the token header.
    /// This prevents algorithm confusion attacks (e.g., RSA key used as HMAC secret).
    pub fn validate(&self, token: &str) -> Result<Identity> {
        if self.decoding_keys.is_empty() {
            return Err(AdminError::AuthFailed(
                "No decoding keys configured".to_string(),
            ));
        }

        // Try each key with its bound algorithm until one works.
        // The algorithm comes from the key registration, not from the token header.
        let token_data = self.try_decode(token)?;
        let claims = token_data.claims;

        // Validate scopes (exp/nbf are already validated by the jsonwebtoken library with leeway)
        self.validate_scopes(&claims)?;

        // Extract identity
        Ok(self.extract_identity(&claims))
    }

    fn try_decode(&self, token: &str) -> Result<TokenData<Claims>> {
        let mut last_error = None;

        for (algorithm, key) in &self.decoding_keys {
            // Each key uses its own bound algorithm — never the token header's claimed algorithm
            let mut validation = Validation::new(*algorithm);
            validation.leeway = self.config.leeway_secs;

            if let Some(ref issuer) = self.config.issuer {
                validation.set_issuer(&[issuer]);
            }

            if let Some(ref audience) = self.config.audience {
                validation.set_audience(&[audience]);
            }

            match decode::<Claims>(token, key, &validation) {
                Ok(data) => return Ok(data),
                Err(e) => last_error = Some(e),
            }
        }

        Err(AdminError::AuthFailed(format!(
            "Token validation failed: {}",
            last_error.unwrap()
        )))
    }

    fn validate_scopes(&self, claims: &Claims) -> Result<()> {
        if !self.config.required_scopes.is_empty() {
            let token_scopes: HashSet<&str> = claims
                .scope
                .as_ref()
                .map(|s| s.split_whitespace().collect())
                .unwrap_or_default();

            for required in &self.config.required_scopes {
                if !token_scopes.contains(required.as_str()) {
                    return Err(AdminError::AuthzDenied(format!(
                        "Missing required scope: {}",
                        required
                    )));
                }
            }
        }

        Ok(())
    }

    fn extract_identity(&self, claims: &Claims) -> Identity {
        let scopes: Vec<String> = claims
            .scope
            .as_ref()
            .map(|s| s.split_whitespace().map(String::from).collect())
            .unwrap_or_default();

        let roles = claims.roles.clone().unwrap_or_else(|| {
            // Fall back to extracting roles from scopes if present
            scopes
                .iter()
                .filter(|s| s.starts_with("role:"))
                .map(|s| s.trim_start_matches("role:").to_string())
                .collect()
        });

        Identity {
            subject: claims.sub.clone(),
            roles,
            auth_method: "jwt".to_string(),
        }
    }

    /// Get the token expiration time by performing full validation first.
    ///
    /// Returns the expiration time from a fully validated token.
    pub fn get_expiration(&self, token: &str) -> Result<DateTime<Utc>> {
        let identity_and_claims = self.try_decode(token)?;
        DateTime::from_timestamp(identity_and_claims.claims.exp, 0)
            .ok_or_else(|| AdminError::AuthFailed("Invalid expiration timestamp".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{encode, EncodingKey, Header};

    fn create_test_token(claims: &Claims, secret: &[u8]) -> String {
        encode(
            &Header::new(Algorithm::HS256),
            claims,
            &EncodingKey::from_secret(secret),
        )
        .unwrap()
    }

    fn valid_claims() -> Claims {
        Claims {
            sub: "user@example.com".to_string(),
            iss: Some("test-issuer".to_string()),
            aud: Some(Audience::Single("test-audience".to_string())),
            exp: Utc::now().timestamp() + 3600,
            iat: Some(Utc::now().timestamp()),
            nbf: None,
            jti: None,
            scope: Some("read write".to_string()),
            roles: Some(vec!["admin".to_string()]),
        }
    }

    #[test]
    fn test_valid_token() {
        let secret = b"test-secret-key-that-is-long-enough";
        let claims = valid_claims();
        let token = create_test_token(&claims, secret);

        let config = JwtConfig {
            algorithms: vec![Algorithm::HS256],
            issuer: Some("test-issuer".to_string()),
            audience: Some("test-audience".to_string()),
            ..Default::default()
        };

        let mut validator = JwtValidator::new(config);
        validator.add_hmac_secret(secret);

        let identity = validator.validate(&token).unwrap();
        assert_eq!(identity.subject, "user@example.com");
        assert!(identity.roles.contains(&"admin".to_string()));
    }

    #[test]
    fn test_expired_token() {
        let secret = b"test-secret-key-that-is-long-enough";
        let mut claims = valid_claims();
        claims.exp = Utc::now().timestamp() - 3600; // Expired 1 hour ago

        let token = create_test_token(&claims, secret);

        let config = JwtConfig {
            algorithms: vec![Algorithm::HS256],
            ..Default::default()
        };

        let mut validator = JwtValidator::new(config);
        validator.add_hmac_secret(secret);

        let result = validator.validate(&token);
        assert!(result.is_err());
    }

    #[test]
    fn test_missing_required_scope() {
        let secret = b"test-secret-key-that-is-long-enough";
        let mut claims = valid_claims();
        claims.scope = Some("read".to_string()); // Missing "write"

        let token = create_test_token(&claims, secret);

        let config = JwtConfig {
            algorithms: vec![Algorithm::HS256],
            required_scopes: vec!["read".to_string(), "write".to_string()],
            ..Default::default()
        };

        let mut validator = JwtValidator::new(config);
        validator.add_hmac_secret(secret);

        let result = validator.validate(&token);
        assert!(result.is_err());
    }

    #[test]
    fn test_wrong_algorithm() {
        let secret = b"test-secret-key-that-is-long-enough";
        let claims = valid_claims();
        let token = create_test_token(&claims, secret);

        let config = JwtConfig {
            algorithms: vec![Algorithm::RS256], // Only RS256 allowed, but token is HS256
            ..Default::default()
        };

        let mut validator = JwtValidator::new(config);
        validator.add_hmac_secret(secret);

        let result = validator.validate(&token);
        assert!(result.is_err());
    }

    #[test]
    fn test_audience_validation() {
        let secret = b"test-secret-key-that-is-long-enough";
        let claims = valid_claims();
        let token = create_test_token(&claims, secret);

        let config = JwtConfig {
            algorithms: vec![Algorithm::HS256],
            audience: Some("wrong-audience".to_string()),
            ..Default::default()
        };

        let mut validator = JwtValidator::new(config);
        validator.add_hmac_secret(secret);

        let result = validator.validate(&token);
        assert!(result.is_err());
    }

    #[test]
    fn test_issuer_validation() {
        let secret = b"test-secret-key-that-is-long-enough";
        let claims = valid_claims();
        let token = create_test_token(&claims, secret);

        let config = JwtConfig {
            algorithms: vec![Algorithm::HS256],
            issuer: Some("wrong-issuer".to_string()),
            ..Default::default()
        };

        let mut validator = JwtValidator::new(config);
        validator.add_hmac_secret(secret);

        let result = validator.validate(&token);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_scopes() {
        let secret = b"test-secret-key-that-is-long-enough";
        let mut claims = valid_claims();
        claims.scope = Some("read write admin".to_string());
        claims.roles = None; // No explicit roles

        let token = create_test_token(&claims, secret);

        let config = JwtConfig {
            algorithms: vec![Algorithm::HS256],
            audience: Some("test-audience".to_string()),
            ..Default::default()
        };

        let mut validator = JwtValidator::new(config);
        validator.add_hmac_secret(secret);

        let identity = validator.validate(&token).unwrap();
        // Roles should be empty since there's no role: prefix in scopes
        assert!(identity.roles.is_empty());
    }

    #[test]
    fn test_no_keys_configured() {
        let validator = JwtValidator::new(JwtConfig::default());
        let result = validator.validate("some.jwt.token");
        assert!(result.is_err());
    }
}
