//! Remote HTTP runtime for MCP servers.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use colloid_core::{JsonRpcRequest, JsonRpcResponse, Transport};
use reqwest::Client;
use tokio::sync::Mutex;
use url::Url;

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
    /// Allow connections to private/internal networks (default: false for security)
    pub allow_private_networks: bool,
}

/// Check if an IPv4 address is private/internal.
fn is_private_ipv4(ip: &Ipv4Addr) -> bool {
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        // Cloud metadata endpoints (169.254.x.x)
        || (ip.octets()[0] == 169 && ip.octets()[1] == 254)
        // AWS/GCP/Azure metadata (169.254.169.254)
        || *ip == Ipv4Addr::new(169, 254, 169, 254)
}

/// Check if an IPv6 address is private/internal.
fn is_private_ipv6(ip: &Ipv6Addr) -> bool {
    ip.is_loopback() || ip.is_unspecified()
        // Unique local (fc00::/7)
        || (ip.segments()[0] & 0xfe00) == 0xfc00
        // Link-local (fe80::/10)
        || (ip.segments()[0] & 0xffc0) == 0xfe80
}

/// Check if an IP address is private/internal.
fn is_private_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_ipv4(v4),
        IpAddr::V6(v6) => is_private_ipv6(v6),
    }
}

/// Validate a URL for SSRF protection.
fn validate_url_for_ssrf(url: &str, allow_private: bool) -> Result<Url> {
    let parsed = Url::parse(url).map_err(|e| ServerError::Config(format!("Invalid URL: {}", e)))?;

    // Only allow http and https schemes
    match parsed.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(ServerError::Config(format!(
                "Unsupported URL scheme: {} (only http/https allowed)",
                scheme
            )))
        }
    }

    // Get host
    let host = parsed
        .host_str()
        .ok_or_else(|| ServerError::Config("URL has no host".to_string()))?;

    // Resolve hostname to IP addresses
    let port = parsed
        .port()
        .unwrap_or(if parsed.scheme() == "https" { 443 } else { 80 });
    let socket_addr = format!("{}:{}", host, port);

    // Check if this is a raw IP address
    if let Ok(ip) = host.parse::<IpAddr>() {
        if !allow_private && is_private_ip(&ip) {
            return Err(ServerError::Config(format!(
                "SSRF protection: private IP address not allowed: {}",
                ip
            )));
        }
    } else {
        // Resolve hostname and check all resolved IPs
        match socket_addr.to_socket_addrs() {
            Ok(addrs) => {
                for addr in addrs {
                    if !allow_private && is_private_ip(&addr.ip()) {
                        return Err(ServerError::Config(format!(
                            "SSRF protection: hostname {} resolves to private IP {}",
                            host,
                            addr.ip()
                        )));
                    }
                }
            }
            Err(e) => {
                // DNS resolution failed — fail closed to prevent SSRF via DNS rebinding
                return Err(ServerError::Config(format!(
                    "SSRF protection: failed to resolve hostname '{}': {}",
                    host, e
                )));
            }
        }
    }

    Ok(parsed)
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            url: "http://localhost:3001".to_string(),
            auth_header: None,
            timeout_secs: 30,
            allow_private_networks: false,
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
    ///
    /// Validates the URL for SSRF protection before connecting.
    pub async fn connect(&self, config: &RemoteConfig) -> Result<Box<dyn Transport>> {
        // SSRF protection: validate URL before connecting
        validate_url_for_ssrf(&config.url, config.allow_private_networks)?;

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
        assert!(!config.allow_private_networks);
    }

    #[test]
    fn test_mcp_endpoint() {
        let config = RemoteConfig {
            url: "http://example.com/api".to_string(),
            allow_private_networks: true, // Allow for test
            ..Default::default()
        };
        let transport = RemoteTransport::new(config).unwrap();
        assert_eq!(transport.mcp_endpoint(), "http://example.com/api/mcp");
    }

    #[test]
    fn test_mcp_endpoint_trailing_slash() {
        let config = RemoteConfig {
            url: "http://example.com/api/".to_string(),
            allow_private_networks: true, // Allow for test
            ..Default::default()
        };
        let transport = RemoteTransport::new(config).unwrap();
        assert_eq!(transport.mcp_endpoint(), "http://example.com/api/mcp");
    }

    #[test]
    fn test_ssrf_blocks_private_ipv4() {
        // Should block private IPs when allow_private_networks is false
        assert!(validate_url_for_ssrf("http://192.168.1.1:3001", false).is_err());
        assert!(validate_url_for_ssrf("http://10.0.0.1:3001", false).is_err());
        assert!(validate_url_for_ssrf("http://172.16.0.1:3001", false).is_err());
        assert!(validate_url_for_ssrf("http://127.0.0.1:3001", false).is_err());
        assert!(validate_url_for_ssrf("http://169.254.169.254:80", false).is_err());
    }

    #[test]
    fn test_ssrf_allows_private_when_enabled() {
        // Should allow private IPs when allow_private_networks is true
        assert!(validate_url_for_ssrf("http://192.168.1.1:3001", true).is_ok());
        assert!(validate_url_for_ssrf("http://127.0.0.1:3001", true).is_ok());
    }

    #[test]
    fn test_ssrf_blocks_invalid_schemes() {
        assert!(validate_url_for_ssrf("file:///etc/passwd", false).is_err());
        assert!(validate_url_for_ssrf("ftp://example.com", false).is_err());
        assert!(validate_url_for_ssrf("gopher://example.com", false).is_err());
    }

    #[test]
    fn test_ssrf_allows_http_https() {
        // Public IPs should be allowed
        assert!(validate_url_for_ssrf("http://8.8.8.8:3001", false).is_ok());
        assert!(validate_url_for_ssrf("https://8.8.8.8:443", false).is_ok());
    }

    #[test]
    fn test_ssrf_blocks_unresolvable_hostname() {
        // DNS failure should fail closed
        let result = validate_url_for_ssrf("http://this-host-does-not-exist.invalid:3001", false);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("SSRF protection"));
    }

    #[test]
    fn test_private_ip_detection() {
        // Private IPv4
        assert!(is_private_ipv4(&Ipv4Addr::new(192, 168, 1, 1)));
        assert!(is_private_ipv4(&Ipv4Addr::new(10, 0, 0, 1)));
        assert!(is_private_ipv4(&Ipv4Addr::new(172, 16, 0, 1)));
        assert!(is_private_ipv4(&Ipv4Addr::new(127, 0, 0, 1)));
        assert!(is_private_ipv4(&Ipv4Addr::new(169, 254, 169, 254)));

        // Public IPv4
        assert!(!is_private_ipv4(&Ipv4Addr::new(8, 8, 8, 8)));
        assert!(!is_private_ipv4(&Ipv4Addr::new(1, 1, 1, 1)));
    }
}
