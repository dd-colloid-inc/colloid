//! OAuth 2.1 / OpenID Connect provider.
//!
//! Implements OAuth 2.1 with PKCE (required) and optional DPoP support.

use std::time::Duration;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use openidconnect::core::{
    CoreAuthenticationFlow, CoreClient, CoreProviderMetadata, CoreTokenResponse,
};
use openidconnect::reqwest::async_http_client;
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, IssuerUrl, Nonce, OAuth2TokenResponse,
    PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, RefreshToken, Scope,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::Identity;
use crate::{AdminError, Result};

/// OAuth 2.1 configuration.
#[derive(Debug, Clone)]
pub struct OAuth2Config {
    /// OIDC issuer URL (e.g., `https://accounts.google.com`)
    pub issuer: String,
    /// Client ID
    pub client_id: String,
    /// Client secret (optional for public clients)
    pub client_secret: Option<String>,
    /// Redirect URI for authorization callback
    pub redirect_uri: String,
    /// Required scopes
    pub scopes: Vec<String>,
    /// Expected audience for token validation
    pub audience: Option<String>,
    /// Enable DPoP (Demonstrating Proof of Possession)
    pub dpop_enabled: bool,
    /// Enable refresh token rotation
    pub refresh_token_rotation: bool,
    /// Token request timeout
    pub timeout: Duration,
}

impl Default for OAuth2Config {
    fn default() -> Self {
        Self {
            issuer: String::new(),
            client_id: String::new(),
            client_secret: None,
            redirect_uri: "http://localhost:8080/callback".to_string(),
            scopes: vec![
                "openid".to_string(),
                "profile".to_string(),
                "email".to_string(),
            ],
            audience: None,
            dpop_enabled: false,
            refresh_token_rotation: true,
            timeout: Duration::from_secs(30),
        }
    }
}

/// Token set returned from token exchange.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenSet {
    /// Access token
    pub access_token: String,
    /// Refresh token (if granted)
    pub refresh_token: Option<String>,
    /// ID token (for OIDC)
    pub id_token: Option<String>,
    /// Token type (Bearer or DPoP)
    pub token_type: String,
    /// Expiration time in seconds
    pub expires_in: Option<u64>,
    /// Granted scopes
    pub scope: Option<String>,
}

/// Authorization request data to store during the OAuth flow.
#[derive(Debug, Clone)]
pub struct AuthorizationRequest {
    /// CSRF token for state validation
    pub csrf_token: String,
    /// Nonce for ID token validation
    pub nonce: String,
    /// PKCE code verifier (required in OAuth 2.1)
    pub pkce_verifier: String,
    /// Requested scopes
    pub scopes: Vec<String>,
    /// Optional redirect after authentication
    pub redirect_after: Option<String>,
}

/// OAuth 2.1 provider.
pub struct OAuth2Provider {
    config: OAuth2Config,
    client: Option<CoreClient>,
}

impl OAuth2Provider {
    /// Create a new OAuth 2.1 provider (without discovery).
    pub fn new(config: OAuth2Config) -> Self {
        Self {
            config,
            client: None,
        }
    }

    /// Initialize the provider with OIDC discovery.
    pub async fn discover(&mut self) -> Result<()> {
        let issuer_url = IssuerUrl::new(self.config.issuer.clone())
            .map_err(|e| AdminError::AuthFailed(format!("Invalid issuer URL: {}", e)))?;

        // Perform OIDC discovery
        let provider_metadata = CoreProviderMetadata::discover_async(issuer_url, async_http_client)
            .await
            .map_err(|e| AdminError::AuthFailed(format!("OIDC discovery failed: {}", e)))?;

        // Create client
        let client_id = ClientId::new(self.config.client_id.clone());
        let client_secret = self.config.client_secret.clone().map(ClientSecret::new);

        let redirect_url = RedirectUrl::new(self.config.redirect_uri.clone())
            .map_err(|e| AdminError::AuthFailed(format!("Invalid redirect URI: {}", e)))?;

        let client =
            CoreClient::from_provider_metadata(provider_metadata, client_id, client_secret)
                .set_redirect_uri(redirect_url);

        self.client = Some(client);

        tracing::info!(issuer = %self.config.issuer, "OIDC discovery completed");

        Ok(())
    }

    /// Generate an authorization URL with PKCE.
    pub fn authorize_url(
        &self,
        extra_scopes: Option<Vec<String>>,
    ) -> Result<(String, AuthorizationRequest)> {
        let client = self.client.as_ref().ok_or_else(|| {
            AdminError::AuthFailed(
                "OAuth2 provider not initialized. Call discover() first.".to_string(),
            )
        })?;

        // Generate PKCE challenge (required in OAuth 2.1)
        let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();

        // Build authorization request
        let mut auth_request = client.authorize_url(
            CoreAuthenticationFlow::AuthorizationCode,
            CsrfToken::new_random,
            Nonce::new_random,
        );

        // Add configured scopes
        for scope in &self.config.scopes {
            auth_request = auth_request.add_scope(Scope::new(scope.clone()));
        }

        // Add extra scopes if provided
        if let Some(scopes) = &extra_scopes {
            for scope in scopes {
                auth_request = auth_request.add_scope(Scope::new(scope.clone()));
            }
        }

        // Add PKCE challenge
        auth_request = auth_request.set_pkce_challenge(pkce_challenge);

        let (auth_url, csrf_token, nonce) = auth_request.url();

        let auth_request_data = AuthorizationRequest {
            csrf_token: csrf_token.secret().clone(),
            nonce: nonce.secret().clone(),
            pkce_verifier: pkce_verifier.secret().clone(),
            scopes: self.config.scopes.clone(),
            redirect_after: None,
        };

        Ok((auth_url.to_string(), auth_request_data))
    }

    /// Exchange authorization code for tokens.
    pub async fn exchange_code(
        &self,
        code: &str,
        auth_request: &AuthorizationRequest,
    ) -> Result<TokenSet> {
        let client = self
            .client
            .as_ref()
            .ok_or_else(|| AdminError::AuthFailed("OAuth2 provider not initialized".to_string()))?;

        let pkce_verifier = PkceCodeVerifier::new(auth_request.pkce_verifier.clone());

        let token_response: CoreTokenResponse = client
            .exchange_code(AuthorizationCode::new(code.to_string()))
            .set_pkce_verifier(pkce_verifier)
            .request_async(async_http_client)
            .await
            .map_err(|e| AdminError::AuthFailed(format!("Token exchange failed: {}", e)))?;

        let access_token = token_response.access_token().secret().clone();
        let refresh_token = token_response.refresh_token().map(|t| t.secret().clone());
        let id_token = token_response
            .extra_fields()
            .id_token()
            .map(|t| t.to_string());
        let expires_in = token_response.expires_in().map(|d| d.as_secs());
        let scope = token_response.scopes().map(|s| {
            s.iter()
                .map(|sc| sc.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        });

        Ok(TokenSet {
            access_token,
            refresh_token,
            id_token,
            token_type: "Bearer".to_string(),
            expires_in,
            scope,
        })
    }

    /// Refresh an access token.
    pub async fn refresh_token(&self, refresh_token: &str) -> Result<TokenSet> {
        let client = self
            .client
            .as_ref()
            .ok_or_else(|| AdminError::AuthFailed("OAuth2 provider not initialized".to_string()))?;

        let token_response: CoreTokenResponse = client
            .exchange_refresh_token(&RefreshToken::new(refresh_token.to_string()))
            .request_async(async_http_client)
            .await
            .map_err(|e| AdminError::AuthFailed(format!("Token refresh failed: {}", e)))?;

        let access_token = token_response.access_token().secret().clone();
        let new_refresh_token = if self.config.refresh_token_rotation {
            token_response.refresh_token().map(|t| t.secret().clone())
        } else {
            Some(refresh_token.to_string())
        };
        let expires_in = token_response.expires_in().map(|d| d.as_secs());
        let scope = token_response.scopes().map(|s| {
            s.iter()
                .map(|sc| sc.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        });

        Ok(TokenSet {
            access_token,
            refresh_token: new_refresh_token,
            id_token: None,
            token_type: "Bearer".to_string(),
            expires_in,
            scope,
        })
    }

    /// Validate CSRF state token.
    ///
    /// Uses constant-time comparison to prevent timing attacks.
    pub fn validate_state(&self, state: &str, auth_request: &AuthorizationRequest) -> Result<()> {
        let state_bytes = state.as_bytes();
        let expected_bytes = auth_request.csrf_token.as_bytes();

        // Length check and constant-time comparison
        let is_valid =
            state_bytes.len() == expected_bytes.len() && state_bytes.ct_eq(expected_bytes).into();

        if !is_valid {
            return Err(AdminError::AuthFailed(
                "Invalid state parameter".to_string(),
            ));
        }
        Ok(())
    }

    /// Generate a DPoP proof for a request.
    pub fn generate_dpop_proof(&self, _method: &str, _url: &str) -> Result<String> {
        if !self.config.dpop_enabled {
            return Err(AdminError::AuthFailed("DPoP is not enabled".to_string()));
        }

        // DPoP proof generation requires a keypair
        // This is a simplified placeholder - full implementation would use
        // a proper JWK keypair and sign the proof
        Err(AdminError::AuthFailed(
            "DPoP proof generation not yet implemented".to_string(),
        ))
    }

    /// Get the issuer URL.
    pub fn issuer(&self) -> &str {
        &self.config.issuer
    }

    /// Check if the provider is initialized.
    pub fn is_initialized(&self) -> bool {
        self.client.is_some()
    }
}

/// PKCE utilities for OAuth 2.1.
pub struct Pkce;

impl Pkce {
    /// Generate a random code verifier (43-128 characters).
    pub fn generate_verifier() -> String {
        let mut rng = rand::thread_rng();
        let bytes: Vec<u8> = (0..32).map(|_| rng.gen()).collect();
        URL_SAFE_NO_PAD.encode(&bytes)
    }

    /// Generate code challenge from verifier using S256 method.
    pub fn generate_challenge(verifier: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(verifier.as_bytes());
        let hash = hasher.finalize();
        URL_SAFE_NO_PAD.encode(hash)
    }

    /// Verify that a challenge matches the verifier.
    ///
    /// Uses constant-time comparison to prevent timing attacks.
    pub fn verify(verifier: &str, challenge: &str) -> bool {
        let computed = Self::generate_challenge(verifier);
        let computed_bytes = computed.as_bytes();
        let challenge_bytes = challenge.as_bytes();

        computed_bytes.len() == challenge_bytes.len()
            && computed_bytes.ct_eq(challenge_bytes).into()
    }
}

/// Token introspection response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenIntrospection {
    /// Whether the token is active
    pub active: bool,
    /// Token scopes
    #[serde(default)]
    pub scope: Option<String>,
    /// Client ID the token was issued to
    #[serde(default)]
    pub client_id: Option<String>,
    /// Subject (user identifier)
    #[serde(default)]
    pub sub: Option<String>,
    /// Expiration timestamp
    #[serde(default)]
    pub exp: Option<i64>,
    /// Token type
    #[serde(default)]
    pub token_type: Option<String>,
}

impl TokenIntrospection {
    /// Extract identity from introspection response.
    pub fn to_identity(&self) -> Option<Identity> {
        if !self.active {
            return None;
        }

        let subject = self.sub.clone()?;
        let scopes: Vec<String> = self
            .scope
            .as_ref()
            .map(|s| s.split_whitespace().map(String::from).collect())
            .unwrap_or_default();

        // Extract roles from scopes (role: prefix)
        let roles: Vec<String> = scopes
            .iter()
            .filter(|s| s.starts_with("role:"))
            .map(|s| s.trim_start_matches("role:").to_string())
            .collect();

        Some(Identity {
            subject,
            roles,
            auth_method: "oauth2".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pkce_generate_verifier() {
        let verifier = Pkce::generate_verifier();
        // Base64 URL-safe encoding of 32 bytes = 43 characters
        assert!(verifier.len() >= 43);
        // Should only contain URL-safe characters
        assert!(verifier
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn test_pkce_challenge() {
        let verifier = Pkce::generate_verifier();
        let challenge = Pkce::generate_challenge(&verifier);

        // SHA256 hash in base64 = 43 characters
        assert_eq!(challenge.len(), 43);

        // Same verifier should produce same challenge
        assert_eq!(challenge, Pkce::generate_challenge(&verifier));
    }

    #[test]
    fn test_pkce_verify() {
        let verifier = Pkce::generate_verifier();
        let challenge = Pkce::generate_challenge(&verifier);

        assert!(Pkce::verify(&verifier, &challenge));
        assert!(!Pkce::verify("wrong_verifier", &challenge));
    }

    #[test]
    fn test_oauth2_config_default() {
        let config = OAuth2Config::default();
        assert!(config.scopes.contains(&"openid".to_string()));
        assert!(config.scopes.contains(&"profile".to_string()));
        assert!(config.scopes.contains(&"email".to_string()));
        assert!(!config.dpop_enabled);
        assert!(config.refresh_token_rotation);
    }

    #[test]
    fn test_token_introspection_to_identity() {
        let introspection = TokenIntrospection {
            active: true,
            scope: Some("openid profile role:admin role:user".to_string()),
            client_id: Some("test-client".to_string()),
            sub: Some("user@example.com".to_string()),
            exp: Some(9999999999),
            token_type: Some("Bearer".to_string()),
        };

        let identity = introspection.to_identity().unwrap();
        assert_eq!(identity.subject, "user@example.com");
        assert!(identity.roles.contains(&"admin".to_string()));
        assert!(identity.roles.contains(&"user".to_string()));
    }

    #[test]
    fn test_token_introspection_inactive() {
        let introspection = TokenIntrospection {
            active: false,
            scope: None,
            client_id: None,
            sub: Some("user@example.com".to_string()),
            exp: None,
            token_type: None,
        };

        assert!(introspection.to_identity().is_none());
    }

    #[test]
    fn test_provider_not_initialized() {
        let config = OAuth2Config {
            issuer: "https://example.com".to_string(),
            client_id: "test-client".to_string(),
            ..Default::default()
        };
        let provider = OAuth2Provider::new(config);

        assert!(!provider.is_initialized());

        let result = provider.authorize_url(None);
        assert!(result.is_err());
    }
}
