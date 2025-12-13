//! Remote HTTP runtime for MCP servers.

use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use colloid_core::{JsonRpcRequest, JsonRpcResponse, Transport};
use reqwest::Client;
use tokio::sync::Mutex;

use crate::{Result, ServerError};

/// Configuration for remote HTTP server.
#[derive(Debug, Clone)]
pub struct RemoteConfig {
    /// Base URL of the remote MCP server (e.g., "http://localhost:3001")
    pub url: String,
    /// Optional authorization header value
    pub auth_header: Option<String>,
    /// Request timeout in seconds (default: 30)
    pub timeout_secs: u64,
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            url: "http://localhost:3001".to_string(),
            auth_header: None,
            timeout_secs: 30,
        }
    }
}

/// Transport for remote HTTP MCP server.
pub struct RemoteTransport {
    client: Client,
    config: RemoteConfig,
    connected: AtomicBool,
    /// Buffer for received responses (for request/response pairing)
    response_buffer: Mutex<Option<JsonRpcResponse>>,
}

impl RemoteTransport {
    pub fn new(config: RemoteConfig) -> Result<Self> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|e| ServerError::Transport(e.to_string()))?;

        Ok(Self {
            client,
            config,
            connected: AtomicBool::new(true),
            response_buffer: Mutex::new(None),
        })
    }

    fn mcp_endpoint(&self) -> String {
        format!("{}/mcp", self.config.url.trim_end_matches('/'))
    }
}

#[async_trait]
impl Transport for RemoteTransport {
    async fn send(&self, request: &JsonRpcRequest) -> colloid_core::Result<()> {
        if !self.is_connected() {
            return Err(colloid_core::CoreError::Transport(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "Remote transport not connected",
            )));
        }

        let mut req_builder = self.client.post(self.mcp_endpoint()).json(request);

        // Add authorization header if configured
        if let Some(ref auth) = self.config.auth_header {
            req_builder = req_builder.header("Authorization", auth);
        }

        let response = req_builder.send().await.map_err(|e| {
            self.connected.store(false, Ordering::SeqCst);
            colloid_core::CoreError::Transport(std::io::Error::new(
                std::io::ErrorKind::ConnectionRefused,
                e.to_string(),
            ))
        })?;

        if !response.status().is_success() {
            return Err(colloid_core::CoreError::Protocol(format!(
                "Remote server returned status: {}",
                response.status()
            )));
        }

        let json_response: JsonRpcResponse = response.json().await.map_err(|e| {
            colloid_core::CoreError::Serialization(serde_json::Error::io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )))
        })?;

        // Store response in buffer for receive()
        let mut buffer = self.response_buffer.lock().await;
        *buffer = Some(json_response);

        Ok(())
    }

    async fn receive(&self) -> colloid_core::Result<JsonRpcResponse> {
        let mut buffer = self.response_buffer.lock().await;

        buffer
            .take()
            .ok_or_else(|| colloid_core::CoreError::Protocol("No response available".to_string()))
    }

    async fn close(&self) -> colloid_core::Result<()> {
        self.connected.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}

/// Runtime for managing remote HTTP MCP servers.
pub struct RemoteRuntime;

impl RemoteRuntime {
    pub fn new() -> Self {
        Self
    }

    /// Connect to a remote MCP server.
    pub async fn connect(&self, config: &RemoteConfig) -> Result<Box<dyn Transport>> {
        let transport = RemoteTransport::new(config.clone())?;

        // Optionally ping the server to verify connectivity
        let health_url = format!("{}/health", config.url.trim_end_matches('/'));
        let client = Client::new();

        match client
            .get(&health_url)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                tracing::debug!(url = %config.url, "Connected to remote MCP server");
            }
            Ok(resp) => {
                tracing::warn!(
                    url = %config.url,
                    status = %resp.status(),
                    "Remote server health check returned non-success status"
                );
            }
            Err(e) => {
                tracing::warn!(
                    url = %config.url,
                    error = %e,
                    "Failed to reach remote server health endpoint, proceeding anyway"
                );
            }
        }

        Ok(Box::new(transport))
    }
}

impl Default for RemoteRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remote_config_default() {
        let config = RemoteConfig::default();
        assert_eq!(config.url, "http://localhost:3001");
        assert!(config.auth_header.is_none());
        assert_eq!(config.timeout_secs, 30);
    }

    #[test]
    fn test_mcp_endpoint() {
        let config = RemoteConfig {
            url: "http://example.com/api".to_string(),
            ..Default::default()
        };
        let transport = RemoteTransport::new(config).unwrap();
        assert_eq!(transport.mcp_endpoint(), "http://example.com/api/mcp");
    }

    #[test]
    fn test_mcp_endpoint_trailing_slash() {
        let config = RemoteConfig {
            url: "http://example.com/api/".to_string(),
            ..Default::default()
        };
        let transport = RemoteTransport::new(config).unwrap();
        assert_eq!(transport.mcp_endpoint(), "http://example.com/api/mcp");
    }
}
