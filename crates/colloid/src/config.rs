//! Configuration management for Colloid.

use std::collections::HashMap;
use std::path::Path;

use colloid_core::inspection::InspectionConfig;
use serde::Deserialize;
use thiserror::Error;

/// Minimum encryption key length (32 bytes = 256 bits for AES-256).
const MIN_ENCRYPTION_KEY_LENGTH: usize = 64; // 32 bytes in hex = 64 chars

/// Configuration validation errors.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Invalid port: {0} (must be 1-65535)")]
    InvalidPort(u16),

    #[error("Empty server ID at index {0}")]
    EmptyServerId(usize),

    #[error("Duplicate server ID: {0}")]
    DuplicateServerId(String),

    #[error("Empty command for server: {0}")]
    EmptyCommand(String),

    #[error("API key too short for subject '{0}' (minimum 32 characters required for security)")]
    ApiKeyTooShort(String),

    #[error("Rate limit requests_per_minute must be > 0")]
    InvalidRateLimit,

    #[error("Encryption key too short (minimum 64 hex characters / 32 bytes required)")]
    EncryptionKeyTooShort,

    #[error("Invalid encryption key format (must be hex string)")]
    InvalidEncryptionKey,

    #[error("Secrets enabled but no encryption key provided (set encryption_key_env or COLLOID_ENCRYPTION_KEY)")]
    MissingEncryptionKey,

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("YAML parse error: {0}")]
    Yaml(#[from] serde_yaml::Error),
}

/// Gateway configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub rate_limit: RateLimitConfig,
    #[serde(default)]
    pub servers: Vec<McpServerConfig>,
    #[serde(default)]
    pub workflows: WorkflowsConfig,
    /// MCP Call Inspection configuration.
    #[serde(default)]
    pub inspection: InspectionConfig,
    /// Secrets management configuration.
    #[serde(default)]
    pub secrets: SecretsConfig,
}

/// Secrets management configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SecretsConfig {
    /// Enable secrets management.
    #[serde(default)]
    pub enabled: bool,
    /// Encryption key in hex format (64 characters = 32 bytes).
    /// Generate with: openssl rand -hex 32
    #[serde(default)]
    pub encryption_key: Option<String>,
    /// Environment variable containing the encryption key.
    #[serde(default)]
    pub encryption_key_env: Option<String>,
    /// Provider type: "memory", "file", "vault", "aws"
    #[serde(default = "default_secrets_provider")]
    pub provider: String,
    /// File path for file provider.
    #[serde(default)]
    pub file_path: Option<String>,
    /// Vault address for vault provider.
    #[serde(default)]
    pub vault_addr: Option<String>,
    /// Vault token (or use VAULT_TOKEN env var).
    #[serde(default)]
    pub vault_token: Option<String>,
    /// Vault mount path.
    #[serde(default = "default_vault_mount")]
    pub vault_mount: String,
    /// AWS region for AWS Secrets Manager.
    #[serde(default)]
    #[allow(dead_code)]
    pub aws_region: Option<String>,
}

fn default_secrets_provider() -> String {
    "memory".to_string()
}

fn default_vault_mount() -> String {
    "secret".to_string()
}

impl SecretsConfig {
    /// Get the encryption key from config or environment.
    pub fn get_encryption_key(&self) -> Option<String> {
        // First try direct key
        if let Some(ref key) = self.encryption_key {
            return Some(key.clone());
        }
        // Then try env var
        if let Some(ref env_var) = self.encryption_key_env {
            return std::env::var(env_var).ok();
        }
        // Default env var
        std::env::var("COLLOID_ENCRYPTION_KEY").ok()
    }

    fn validate(&self) -> Result<(), ConfigError> {
        if !self.enabled {
            return Ok(());
        }

        // Warn about plaintext secrets in config file
        if self.encryption_key.is_some() {
            tracing::warn!(
                "secrets.encryption_key is set directly in config — \
                 use secrets.encryption_key_env or COLLOID_ENCRYPTION_KEY env var instead"
            );
        }
        if self.vault_token.is_some() {
            tracing::warn!(
                "secrets.vault_token is set directly in config — \
                 use VAULT_TOKEN env var instead"
            );
        }

        match self.get_encryption_key() {
            Some(key) => {
                if key.len() < MIN_ENCRYPTION_KEY_LENGTH {
                    return Err(ConfigError::EncryptionKeyTooShort);
                }
                // Validate hex format
                if hex::decode(&key).is_err() {
                    return Err(ConfigError::InvalidEncryptionKey);
                }
            }
            None => {
                // Encryption key is required when secrets are enabled
                return Err(ConfigError::MissingEncryptionKey);
            }
        }
        Ok(())
    }
}

/// Workflows configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct WorkflowsConfig {
    /// Directory to load workflow definitions from.
    #[serde(default)]
    pub directory: Option<String>,
    /// Inline workflow definitions.
    #[serde(default)]
    pub definitions: Vec<WorkflowDefinition>,
}

/// Workflow definition in config.
#[derive(Debug, Clone, Deserialize)]
pub struct WorkflowDefinition {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub steps: Vec<WorkflowStepConfig>,
}

/// Workflow step configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct WorkflowStepConfig {
    pub id: String,
    pub tool: String,
    #[serde(default)]
    pub inputs: std::collections::HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub condition: Option<String>,
}

impl Config {
    /// Load configuration from a YAML file.
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = serde_yaml::from_str(&content)?;
        config.validate()?;
        Ok(config)
    }

    /// Validate the configuration.
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.server.validate()?;
        self.auth.validate()?;
        self.rate_limit.validate()?;
        self.secrets.validate()?;
        self.validate_servers()?;
        Ok(())
    }

    fn validate_servers(&self) -> Result<(), ConfigError> {
        let mut seen_ids = std::collections::HashSet::new();

        for (i, server) in self.servers.iter().enumerate() {
            if server.id.is_empty() {
                return Err(ConfigError::EmptyServerId(i));
            }
            if !seen_ids.insert(&server.id) {
                return Err(ConfigError::DuplicateServerId(server.id.clone()));
            }
            // Validate based on runtime type
            match server.runtime.r#type.as_str() {
                "process" => {
                    if server.command.is_empty() {
                        return Err(ConfigError::EmptyCommand(server.id.clone()));
                    }
                }
                "container" => {
                    if server.runtime.image.is_none() {
                        return Err(ConfigError::EmptyCommand(format!(
                            "{}: container runtime requires 'image'",
                            server.id
                        )));
                    }
                }
                "remote" => {
                    if server.runtime.url.is_none() {
                        return Err(ConfigError::EmptyCommand(format!(
                            "{}: remote runtime requires 'url'",
                            server.id
                        )));
                    }
                }
                other => {
                    return Err(ConfigError::EmptyCommand(format!(
                        "{}: unknown runtime type '{}'",
                        server.id, other
                    )));
                }
            }
        }
        Ok(())
    }
}

/// HTTP server configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
}

impl ServerConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if self.port == 0 {
            return Err(ConfigError::InvalidPort(self.port));
        }
        Ok(())
    }
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}

fn default_port() -> u16 {
    3001
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
        }
    }
}

/// Authentication configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AuthConfig {
    #[serde(default)]
    pub api_keys: Vec<ApiKeyConfig>,
}

/// Minimum API key length for security (256 bits of entropy).
const MIN_API_KEY_LENGTH: usize = 32;

impl AuthConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        for key_config in &self.api_keys {
            if key_config.key.len() < MIN_API_KEY_LENGTH {
                return Err(ConfigError::ApiKeyTooShort(key_config.subject.clone()));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiKeyConfig {
    pub key: String,
    pub subject: String,
    #[serde(default)]
    pub roles: Vec<String>,
}

/// Rate limit configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct RateLimitConfig {
    #[serde(default = "default_rpm")]
    pub requests_per_minute: u32,
    #[serde(default = "default_burst")]
    pub burst: u32,
}

impl RateLimitConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if self.requests_per_minute == 0 {
            return Err(ConfigError::InvalidRateLimit);
        }
        Ok(())
    }
}

fn default_rpm() -> u32 {
    60
}

fn default_burst() -> u32 {
    10
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests_per_minute: default_rpm(),
            burst: default_burst(),
        }
    }
}

/// MCP server configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct McpServerConfig {
    /// Unique server identifier.
    pub id: String,
    /// Runtime type configuration.
    #[serde(default)]
    pub runtime: RuntimeConfig,
    /// Command to execute (for process runtime).
    #[serde(default)]
    pub command: String,
    /// Command arguments (for process runtime).
    #[serde(default)]
    pub args: Vec<String>,
    /// Environment variables.
    #[serde(default)]
    pub env: HashMap<String, String>,
}

/// Runtime type configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct RuntimeConfig {
    /// Runtime type: "process" (default), "container", or "remote".
    #[serde(default = "default_runtime_type")]
    pub r#type: String,
    /// Docker image (for container runtime).
    #[serde(default)]
    pub image: Option<String>,
    /// Remote URL (for remote runtime).
    #[serde(default)]
    pub url: Option<String>,
    /// Authorization header for remote runtime.
    #[serde(default)]
    pub auth_header: Option<String>,
    /// Memory limit in bytes for container.
    #[serde(default)]
    pub memory_limit: Option<i64>,
    /// CPU limit for container (e.g., 0.5 = half a CPU).
    #[serde(default)]
    pub cpu_limit: Option<f64>,
    /// Network mode for container: "none", "bridge", "host".
    #[serde(default)]
    pub network_mode: Option<String>,
    /// Read-only filesystem for container.
    #[serde(default)]
    pub read_only: Option<bool>,
    /// Seccomp profile path for container.
    #[serde(default)]
    pub seccomp_profile: Option<String>,
    /// Capabilities to drop (default: ALL).
    #[serde(default)]
    pub cap_drop: Option<Vec<String>>,
    /// Allow private networks for remote runtime.
    #[serde(default)]
    pub allow_private_networks: Option<bool>,
    /// Timeout in seconds for remote runtime.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            r#type: default_runtime_type(),
            image: None,
            url: None,
            auth_header: None,
            memory_limit: None,
            cpu_limit: None,
            network_mode: None,
            read_only: None,
            seccomp_profile: None,
            cap_drop: None,
            allow_private_networks: None,
            timeout_secs: None,
        }
    }
}

fn default_runtime_type() -> String {
    "process".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_config() {
        let config = Config {
            server: ServerConfig::default(),
            auth: AuthConfig::default(),
            rate_limit: RateLimitConfig::default(),
            servers: vec![McpServerConfig {
                id: "test".to_string(),
                runtime: RuntimeConfig::default(),
                command: "echo".to_string(),
                args: vec![],
                env: HashMap::new(),
            }],
            workflows: WorkflowsConfig::default(),
            inspection: InspectionConfig::default(),
            secrets: SecretsConfig::default(),
        };
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_duplicate_server_id() {
        let config = Config {
            servers: vec![
                McpServerConfig {
                    id: "test".to_string(),
                    runtime: RuntimeConfig::default(),
                    command: "echo".to_string(),
                    args: vec![],
                    env: HashMap::new(),
                },
                McpServerConfig {
                    id: "test".to_string(),
                    runtime: RuntimeConfig::default(),
                    command: "echo".to_string(),
                    args: vec![],
                    env: HashMap::new(),
                },
            ],
            ..Default::default()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::DuplicateServerId(_))
        ));
    }

    #[test]
    fn test_empty_command() {
        let config = Config {
            servers: vec![McpServerConfig {
                id: "test".to_string(),
                runtime: RuntimeConfig::default(),
                command: "".to_string(),
                args: vec![],
                env: HashMap::new(),
            }],
            ..Default::default()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::EmptyCommand(_))
        ));
    }

    #[test]
    fn test_secrets_enabled_without_key() {
        let config = Config {
            secrets: SecretsConfig {
                enabled: true,
                encryption_key: None,
                encryption_key_env: None,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::MissingEncryptionKey)
        ));
    }

    #[test]
    fn test_secrets_disabled_without_key_ok() {
        let config = Config {
            secrets: SecretsConfig {
                enabled: false,
                encryption_key: None,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(config.validate().is_ok());
    }
}
