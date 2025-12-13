//! Configuration management for Colloid.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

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
            if server.command.is_empty() {
                return Err(ConfigError::EmptyCommand(server.id.clone()));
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
    pub id: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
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
                command: "echo".to_string(),
                args: vec![],
                env: HashMap::new(),
            }],
            workflows: WorkflowsConfig::default(),
        };
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_duplicate_server_id() {
        let config = Config {
            servers: vec![
                McpServerConfig {
                    id: "test".to_string(),
                    command: "echo".to_string(),
                    args: vec![],
                    env: HashMap::new(),
                },
                McpServerConfig {
                    id: "test".to_string(),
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
}
