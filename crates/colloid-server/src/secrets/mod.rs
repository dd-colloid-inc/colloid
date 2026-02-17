//! Secret management with encryption at rest.
//!
//! Provides secure secret storage with AES-256-GCM encryption and multiple
//! backend providers (Vault, AWS Secrets Manager, file-based, in-memory).

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use std::collections::HashMap;
use std::sync::RwLock;

use crate::error::{Result, ServerError};

/// Nonce size for AES-GCM (96 bits / 12 bytes).
const NONCE_SIZE: usize = 12;

/// Key size for AES-256 (256 bits / 32 bytes).
pub const KEY_SIZE: usize = 32;

/// Trait for secret providers (backends).
#[async_trait]
pub trait SecretProvider: Send + Sync {
    /// Get a secret by path.
    async fn get(&self, path: &str) -> Result<String>;

    /// Set a secret at path.
    async fn set(&self, path: &str, value: &str) -> Result<()>;

    /// Delete a secret at path.
    async fn delete(&self, path: &str) -> Result<()>;

    /// List secrets under a prefix.
    async fn list(&self, prefix: &str) -> Result<Vec<String>>;
}

/// Encrypted secret store with AES-256-GCM.
///
/// Wraps a secret provider and encrypts all values before storage.
/// Uses authenticated encryption (AEAD) to provide both confidentiality
/// and integrity protection.
pub struct SecretStore {
    provider: Box<dyn SecretProvider>,
    cipher: Aes256Gcm,
}

impl SecretStore {
    /// Create a new secret store with the given provider and encryption key.
    ///
    /// The key must be exactly 32 bytes (256 bits) for AES-256.
    ///
    /// # Errors
    ///
    /// Returns an error if the key length is not 32 bytes.
    pub fn new(provider: Box<dyn SecretProvider>, key: &[u8]) -> Result<Self> {
        if key.len() != KEY_SIZE {
            return Err(ServerError::Runtime(format!(
                "Encryption key must be {} bytes, got {}",
                KEY_SIZE,
                key.len()
            )));
        }

        let cipher = Aes256Gcm::new_from_slice(key)
            .map_err(|e| ServerError::Runtime(format!("Invalid encryption key: {}", e)))?;

        Ok(Self { provider, cipher })
    }

    /// Create a new secret store from a hex-encoded key.
    ///
    /// # Errors
    ///
    /// Returns an error if the hex string is invalid or wrong length.
    pub fn from_hex_key(provider: Box<dyn SecretProvider>, hex_key: &str) -> Result<Self> {
        let key = hex_decode(hex_key)?;
        Self::new(provider, &key)
    }

    /// Create a new secret store from a base64-encoded key.
    ///
    /// # Errors
    ///
    /// Returns an error if the base64 string is invalid or wrong length.
    pub fn from_base64_key(provider: Box<dyn SecretProvider>, base64_key: &str) -> Result<Self> {
        let key = BASE64
            .decode(base64_key)
            .map_err(|e| ServerError::Runtime(format!("Invalid base64 key: {}", e)))?;
        Self::new(provider, &key)
    }

    /// Generate a new random encryption key.
    ///
    /// Returns a 32-byte key suitable for AES-256.
    pub fn generate_key() -> [u8; KEY_SIZE] {
        let mut key = [0u8; KEY_SIZE];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut key);
        key
    }

    /// Generate a new random encryption key as hex string.
    pub fn generate_key_hex() -> String {
        hex_encode(&Self::generate_key())
    }

    /// Generate a new random encryption key as base64 string.
    pub fn generate_key_base64() -> String {
        BASE64.encode(Self::generate_key())
    }

    /// Get and decrypt a secret.
    pub async fn get(&self, path: &str) -> Result<String> {
        let encrypted = self.provider.get(path).await?;
        self.decrypt(&encrypted)
    }

    /// Encrypt and store a secret.
    pub async fn set(&self, path: &str, value: &str) -> Result<()> {
        let encrypted = self.encrypt(value)?;
        self.provider.set(path, &encrypted).await
    }

    /// Delete a secret.
    pub async fn delete(&self, path: &str) -> Result<()> {
        self.provider.delete(path).await
    }

    /// List secrets under a prefix.
    pub async fn list(&self, prefix: &str) -> Result<Vec<String>> {
        self.provider.list(prefix).await
    }

    /// Encrypt a plaintext value using AES-256-GCM.
    ///
    /// The output format is: base64(nonce || ciphertext || tag)
    fn encrypt(&self, plaintext: &str) -> Result<String> {
        // Generate random nonce
        let mut nonce_bytes = [0u8; NONCE_SIZE];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut nonce_bytes);
        #[allow(deprecated)]
        let nonce = Nonce::from_slice(&nonce_bytes);

        // Encrypt (includes authentication tag)
        let ciphertext = self
            .cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|e| ServerError::Runtime(format!("Encryption failed: {}", e)))?;

        // Combine nonce + ciphertext and encode as base64
        let mut combined = Vec::with_capacity(NONCE_SIZE + ciphertext.len());
        combined.extend_from_slice(&nonce_bytes);
        combined.extend_from_slice(&ciphertext);

        Ok(BASE64.encode(combined))
    }

    /// Decrypt a ciphertext value using AES-256-GCM.
    ///
    /// Expects format: base64(nonce || ciphertext || tag)
    fn decrypt(&self, encrypted: &str) -> Result<String> {
        // Decode base64
        let combined = BASE64
            .decode(encrypted)
            .map_err(|e| ServerError::Runtime(format!("Invalid base64: {}", e)))?;

        if combined.len() < NONCE_SIZE + 16 {
            // 16 = minimum tag size
            return Err(ServerError::Runtime("Encrypted data too short".to_string()));
        }

        // Split nonce and ciphertext
        let (nonce_bytes, ciphertext) = combined.split_at(NONCE_SIZE);
        #[allow(deprecated)]
        let nonce = Nonce::from_slice(nonce_bytes);

        // Decrypt and verify authentication tag
        let plaintext = self.cipher.decrypt(nonce, ciphertext).map_err(|_| {
            ServerError::Runtime("Decryption failed: invalid key or corrupted data".to_string())
        })?;

        String::from_utf8(plaintext)
            .map_err(|e| ServerError::Runtime(format!("Invalid UTF-8 in decrypted data: {}", e)))
    }
}

/// Helper to decode hex string to bytes.
fn hex_decode(hex_str: &str) -> Result<Vec<u8>> {
    hex::decode(hex_str).map_err(|e| ServerError::Runtime(format!("Invalid hex: {}", e)))
}

/// Helper to encode bytes as hex string.
fn hex_encode(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

// ============================================================================
// Secret Providers
// ============================================================================

/// Validate a secret path to prevent path traversal and injection attacks.
///
/// Rejects paths containing `..`, leading `/`, null bytes, or URL-encoded
/// traversal sequences.
pub fn validate_secret_path(path: &str) -> Result<()> {
    if path.is_empty() {
        return Err(ServerError::Runtime("Secret path cannot be empty".into()));
    }
    if path.contains("..") {
        return Err(ServerError::Runtime(
            "Secret path cannot contain '..'".into(),
        ));
    }
    if path.starts_with('/') {
        return Err(ServerError::Runtime(
            "Secret path cannot start with '/'".into(),
        ));
    }
    if path.contains('\0') {
        return Err(ServerError::Runtime(
            "Secret path cannot contain null bytes".into(),
        ));
    }
    // Block URL-encoded traversal sequences
    let lower = path.to_lowercase();
    if lower.contains("%2e") || lower.contains("%2f") || lower.contains("%5c") {
        return Err(ServerError::Runtime(
            "Secret path cannot contain URL-encoded traversal sequences".into(),
        ));
    }
    Ok(())
}

/// HashiCorp Vault secret provider.
pub struct VaultProvider {
    address: String,
    token: String,
    mount: String,
}

impl VaultProvider {
    /// Create a new Vault provider.
    pub fn new(address: String, token: String, mount: String) -> Self {
        Self {
            address,
            token,
            mount,
        }
    }

    /// Create from environment variables.
    pub fn from_env() -> Result<Self> {
        let address = std::env::var("VAULT_ADDR")
            .map_err(|_| ServerError::Runtime("VAULT_ADDR not set".into()))?;
        let token = std::env::var("VAULT_TOKEN")
            .map_err(|_| ServerError::Runtime("VAULT_TOKEN not set".into()))?;
        let mount = std::env::var("VAULT_MOUNT").unwrap_or_else(|_| "secret".to_string());
        Ok(Self::new(address, token, mount))
    }
}

#[async_trait]
impl SecretProvider for VaultProvider {
    async fn get(&self, path: &str) -> Result<String> {
        validate_secret_path(path)?;
        let url = format!("{}/v1/{}/data/{}", self.address, self.mount, path);

        let client = reqwest::Client::new();
        let response = client
            .get(&url)
            .header("X-Vault-Token", &self.token)
            .send()
            .await
            .map_err(|e| ServerError::Runtime(format!("Vault request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(ServerError::Runtime(format!(
                "Vault returned {}",
                response.status()
            )));
        }

        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ServerError::Runtime(format!("Invalid Vault response: {}", e)))?;

        body["data"]["data"]["value"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| ServerError::Runtime("Secret value not found".into()))
    }

    async fn set(&self, path: &str, value: &str) -> Result<()> {
        validate_secret_path(path)?;
        let url = format!("{}/v1/{}/data/{}", self.address, self.mount, path);

        let client = reqwest::Client::new();
        let response = client
            .post(&url)
            .header("X-Vault-Token", &self.token)
            .json(&serde_json::json!({
                "data": {
                    "value": value
                }
            }))
            .send()
            .await
            .map_err(|e| ServerError::Runtime(format!("Vault request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(ServerError::Runtime(format!(
                "Vault returned {}",
                response.status()
            )));
        }

        Ok(())
    }

    async fn delete(&self, path: &str) -> Result<()> {
        validate_secret_path(path)?;
        let url = format!("{}/v1/{}/metadata/{}", self.address, self.mount, path);

        let client = reqwest::Client::new();
        let response = client
            .delete(&url)
            .header("X-Vault-Token", &self.token)
            .send()
            .await
            .map_err(|e| ServerError::Runtime(format!("Vault request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(ServerError::Runtime(format!(
                "Vault returned {}",
                response.status()
            )));
        }

        Ok(())
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>> {
        validate_secret_path(prefix)?;
        let url = format!(
            "{}/v1/{}/metadata/{}?list=true",
            self.address, self.mount, prefix
        );

        let client = reqwest::Client::new();
        let response = client
            .get(&url)
            .header("X-Vault-Token", &self.token)
            .send()
            .await
            .map_err(|e| ServerError::Runtime(format!("Vault request failed: {}", e)))?;

        if !response.status().is_success() {
            return Ok(vec![]);
        }

        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ServerError::Runtime(format!("Invalid Vault response: {}", e)))?;

        Ok(body["data"]["keys"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default())
    }
}

/// In-memory secret provider for testing.
pub struct MemoryProvider {
    secrets: RwLock<HashMap<String, String>>,
}

impl MemoryProvider {
    pub fn new() -> Self {
        Self {
            secrets: RwLock::new(HashMap::new()),
        }
    }
}

impl Default for MemoryProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SecretProvider for MemoryProvider {
    async fn get(&self, path: &str) -> Result<String> {
        self.secrets
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .get(path)
            .cloned()
            .ok_or_else(|| ServerError::Runtime(format!("Secret not found: {}", path)))
    }

    async fn set(&self, path: &str, value: &str) -> Result<()> {
        self.secrets
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .insert(path.to_string(), value.to_string());
        Ok(())
    }

    async fn delete(&self, path: &str) -> Result<()> {
        self.secrets
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .remove(path);
        Ok(())
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>> {
        Ok(self
            .secrets
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect())
    }
}

/// Environment variable secret provider.
///
/// Reads secrets from environment variables with a configurable prefix.
/// This is useful for Kubernetes secrets mounted as env vars.
pub struct EnvProvider {
    prefix: String,
}

impl EnvProvider {
    /// Create a new environment provider with the given prefix.
    ///
    /// Environment variables are read as: `{prefix}{path}` with `/` replaced by `_`.
    /// Example: prefix="SECRET_", path="db/password" -> reads `SECRET_DB_PASSWORD`
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
        }
    }

    fn env_key(&self, path: &str) -> String {
        format!("{}{}", self.prefix, path.replace('/', "_").to_uppercase())
    }
}

impl Default for EnvProvider {
    fn default() -> Self {
        Self::new("SECRET_")
    }
}

#[async_trait]
impl SecretProvider for EnvProvider {
    async fn get(&self, path: &str) -> Result<String> {
        let key = self.env_key(path);
        std::env::var(&key)
            .map_err(|_| ServerError::Runtime(format!("Environment variable not found: {}", key)))
    }

    async fn set(&self, path: &str, _value: &str) -> Result<()> {
        Err(ServerError::Runtime(format!(
            "EnvProvider is read-only, cannot set: {}",
            path
        )))
    }

    async fn delete(&self, path: &str) -> Result<()> {
        Err(ServerError::Runtime(format!(
            "EnvProvider is read-only, cannot delete: {}",
            path
        )))
    }

    async fn list(&self, _prefix: &str) -> Result<Vec<String>> {
        // Cannot enumerate environment variables by prefix
        Ok(vec![])
    }
}

/// File-based secret provider with encrypted storage.
pub struct FileProvider {
    path: std::path::PathBuf,
    secrets: RwLock<HashMap<String, String>>,
}

impl FileProvider {
    /// Create a new file provider.
    pub fn new(path: std::path::PathBuf) -> Result<Self> {
        let secrets = if path.exists() {
            let content = std::fs::read_to_string(&path)
                .map_err(|e| ServerError::Runtime(format!("Failed to read secrets file: {}", e)))?;
            serde_json::from_str(&content)
                .map_err(|e| ServerError::Runtime(format!("Invalid secrets file format: {}", e)))?
        } else {
            HashMap::new()
        };

        Ok(Self {
            path,
            secrets: RwLock::new(secrets),
        })
    }

    fn save(&self) -> Result<()> {
        let content =
            serde_json::to_string_pretty(&*self.secrets.read().unwrap_or_else(|p| p.into_inner()))
                .map_err(|e| ServerError::Runtime(format!("Failed to serialize secrets: {}", e)))?;

        // Atomic write: write to temp file then rename to prevent corruption on crash
        let tmp_path = self.path.with_extension("tmp");
        std::fs::write(&tmp_path, &content).map_err(|e| {
            ServerError::Runtime(format!("Failed to write temp secrets file: {}", e))
        })?;
        std::fs::rename(&tmp_path, &self.path)
            .map_err(|e| ServerError::Runtime(format!("Failed to rename secrets file: {}", e)))?;
        Ok(())
    }
}

#[async_trait]
impl SecretProvider for FileProvider {
    async fn get(&self, path: &str) -> Result<String> {
        self.secrets
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .get(path)
            .cloned()
            .ok_or_else(|| ServerError::Runtime(format!("Secret not found: {}", path)))
    }

    async fn set(&self, path: &str, value: &str) -> Result<()> {
        self.secrets
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .insert(path.to_string(), value.to_string());
        self.save()
    }

    async fn delete(&self, path: &str) -> Result<()> {
        self.secrets
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .remove(path);
        self.save()
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>> {
        Ok(self
            .secrets
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_memory_provider() {
        let provider = MemoryProvider::new();
        provider.set("db/password", "secret123").await.unwrap();

        let value = provider.get("db/password").await.unwrap();
        assert_eq!(value, "secret123");

        let list = provider.list("db/").await.unwrap();
        assert_eq!(list.len(), 1);

        provider.delete("db/password").await.unwrap();
        assert!(provider.get("db/password").await.is_err());
    }

    #[tokio::test]
    async fn test_secret_store_encrypt_decrypt() {
        let provider = Box::new(MemoryProvider::new());
        let key = SecretStore::generate_key();
        let store = SecretStore::new(provider, &key).unwrap();

        // Store a secret
        store.set("api/token", "my-secret-token-123").await.unwrap();

        // Retrieve and verify
        let value = store.get("api/token").await.unwrap();
        assert_eq!(value, "my-secret-token-123");
    }

    #[tokio::test]
    async fn test_secret_store_different_keys_fail() {
        let provider = Box::new(MemoryProvider::new());
        let key1 = SecretStore::generate_key();
        let store1 = SecretStore::new(provider, &key1).unwrap();

        // Store with key1
        store1.set("secret", "classified").await.unwrap();

        // Try to read with different key
        let provider2 = Box::new(MemoryProvider::new());
        // Copy the encrypted value
        let encrypted = store1.provider.get("secret").await.unwrap();
        provider2.set("secret", &encrypted).await.unwrap();

        let key2 = SecretStore::generate_key();
        let store2 = SecretStore::new(provider2, &key2).unwrap();

        // Should fail to decrypt
        assert!(store2.get("secret").await.is_err());
    }

    #[tokio::test]
    async fn test_secret_store_from_hex_key() {
        let provider = Box::new(MemoryProvider::new());
        let hex_key = SecretStore::generate_key_hex();

        let store = SecretStore::from_hex_key(provider, &hex_key).unwrap();
        store.set("test", "value").await.unwrap();

        let value = store.get("test").await.unwrap();
        assert_eq!(value, "value");
    }

    #[tokio::test]
    async fn test_secret_store_from_base64_key() {
        let provider = Box::new(MemoryProvider::new());
        let base64_key = SecretStore::generate_key_base64();

        let store = SecretStore::from_base64_key(provider, &base64_key).unwrap();
        store.set("test", "value").await.unwrap();

        let value = store.get("test").await.unwrap();
        assert_eq!(value, "value");
    }

    #[tokio::test]
    async fn test_secret_store_invalid_key_length() {
        let provider = Box::new(MemoryProvider::new());
        let short_key = [0u8; 16]; // Too short

        let result = SecretStore::new(provider, &short_key);
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_secret_store_list_and_delete() {
        let provider = Box::new(MemoryProvider::new());
        let key = SecretStore::generate_key();
        let store = SecretStore::new(provider, &key).unwrap();

        store.set("db/host", "localhost").await.unwrap();
        store.set("db/port", "5432").await.unwrap();
        store.set("db/password", "secret").await.unwrap();
        store.set("api/key", "abc123").await.unwrap();

        // List db/ secrets
        let db_secrets = store.list("db/").await.unwrap();
        assert_eq!(db_secrets.len(), 3);

        // Delete one
        store.delete("db/password").await.unwrap();

        let db_secrets = store.list("db/").await.unwrap();
        assert_eq!(db_secrets.len(), 2);
    }

    #[tokio::test]
    async fn test_secret_store_unicode() {
        let provider = Box::new(MemoryProvider::new());
        let key = SecretStore::generate_key();
        let store = SecretStore::new(provider, &key).unwrap();

        let unicode_secret = "пароль 密码 🔐";
        store.set("unicode", unicode_secret).await.unwrap();

        let value = store.get("unicode").await.unwrap();
        assert_eq!(value, unicode_secret);
    }

    #[tokio::test]
    async fn test_secret_store_large_value() {
        let provider = Box::new(MemoryProvider::new());
        let key = SecretStore::generate_key();
        let store = SecretStore::new(provider, &key).unwrap();

        // 1MB of data
        let large_secret: String = (0..1_000_000).map(|_| 'x').collect();
        store.set("large", &large_secret).await.unwrap();

        let value = store.get("large").await.unwrap();
        assert_eq!(value.len(), large_secret.len());
    }

    #[test]
    fn test_hex_encode_decode() {
        let original = [0xde, 0xad, 0xbe, 0xef];
        let encoded = hex_encode(&original);
        assert_eq!(encoded, "deadbeef");

        let decoded = hex_decode(&encoded).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn test_generate_key_length() {
        let key = SecretStore::generate_key();
        assert_eq!(key.len(), KEY_SIZE);

        let hex_key = SecretStore::generate_key_hex();
        assert_eq!(hex_key.len(), KEY_SIZE * 2); // Hex is 2 chars per byte
    }

    #[test]
    fn test_validate_secret_path_valid() {
        assert!(validate_secret_path("db/password").is_ok());
        assert!(validate_secret_path("api/tokens/primary").is_ok());
        assert!(validate_secret_path("simple").is_ok());
    }

    #[test]
    fn test_validate_secret_path_empty() {
        assert!(validate_secret_path("").is_err());
    }

    #[test]
    fn test_validate_secret_path_traversal() {
        assert!(validate_secret_path("../../sys/raw").is_err());
        assert!(validate_secret_path("foo/../bar").is_err());
        assert!(validate_secret_path("..").is_err());
    }

    #[test]
    fn test_validate_secret_path_leading_slash() {
        assert!(validate_secret_path("/absolute/path").is_err());
    }

    #[test]
    fn test_validate_secret_path_null_bytes() {
        assert!(validate_secret_path("path\0injection").is_err());
    }

    #[test]
    fn test_validate_secret_path_url_encoded() {
        assert!(validate_secret_path("%2e%2e/traversal").is_err());
        assert!(validate_secret_path("foo%2fbar").is_err());
        assert!(validate_secret_path("foo%5cbar").is_err());
        // Mixed case encoding
        assert!(validate_secret_path("%2E%2E/traversal").is_err());
    }
}
