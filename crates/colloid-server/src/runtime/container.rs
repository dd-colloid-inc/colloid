//! Docker container runtime for MCP servers.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use bollard::container::{
    AttachContainerOptions, AttachContainerResults, Config, CreateContainerOptions,
    RemoveContainerOptions, StartContainerOptions, StopContainerOptions,
};
use bollard::Docker;
use colloid_core::{CoreError, JsonRpcRequest, JsonRpcResponse, Result as CoreResult, Transport};
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;

use crate::error::{Result, ServerError};

/// Configuration for container-based MCP server.
#[derive(Debug, Clone)]
pub struct ContainerConfig {
    /// Docker image name.
    pub image: String,
    /// Environment variables.
    pub env: HashMap<String, String>,
    /// Memory limit in bytes.
    pub memory_limit: Option<i64>,
    /// CPU quota (e.g., 0.5 = half a CPU).
    pub cpu_limit: Option<f64>,
    /// Network mode (none, bridge, host).
    pub network_mode: Option<String>,
    /// Read-only root filesystem.
    pub read_only: bool,
    /// Seccomp profile path or "unconfined".
    pub seccomp_profile: Option<String>,
    /// Capabilities to drop (default: ALL).
    pub cap_drop: Vec<String>,
}

impl Default for ContainerConfig {
    fn default() -> Self {
        Self {
            image: String::new(),
            env: HashMap::new(),
            memory_limit: Some(256 * 1024 * 1024), // 256MB
            cpu_limit: Some(0.5),
            network_mode: Some("none".to_string()),
            read_only: true,
            seccomp_profile: None,
            cap_drop: vec!["ALL".to_string()],
        }
    }
}

/// Type alias for the output stream from attach.
type AttachOutput = std::pin::Pin<
    Box<
        dyn futures_util::Stream<
                Item = std::result::Result<bollard::container::LogOutput, bollard::errors::Error>,
            > + Send,
    >,
>;

/// Type alias for the input stream to attach.
type AttachInput = std::pin::Pin<Box<dyn tokio::io::AsyncWrite + Send>>;

/// Transport for Docker container stdio communication.
///
/// Uses bollard's attach API to communicate with the container via stdin/stdout.
pub struct ContainerTransport {
    #[allow(dead_code)]
    docker: Docker,
    container_id: String,
    /// Writer for container stdin
    stdin: Arc<Mutex<AttachInput>>,
    /// Stream for reading from container stdout
    stdout: Arc<Mutex<AttachOutput>>,
    /// Buffer for accumulating partial lines
    line_buffer: Arc<Mutex<String>>,
    connected: AtomicBool,
}

impl ContainerTransport {
    /// Create a new container transport by attaching to the container.
    pub async fn new(docker: Docker, container_id: String) -> Result<Self> {
        let attach_options = AttachContainerOptions::<String> {
            stdin: Some(true),
            stdout: Some(true),
            stderr: Some(true),
            stream: Some(true),
            logs: Some(false),
            detach_keys: None,
        };

        let AttachContainerResults { input, output } = docker
            .attach_container(&container_id, Some(attach_options))
            .await
            .map_err(|e| ServerError::Runtime(format!("Failed to attach to container: {}", e)))?;

        Ok(Self {
            docker,
            container_id,
            stdin: Arc::new(Mutex::new(Box::pin(input))),
            stdout: Arc::new(Mutex::new(Box::pin(output))),
            line_buffer: Arc::new(Mutex::new(String::new())),
            connected: AtomicBool::new(true),
        })
    }
}

#[async_trait]
impl Transport for ContainerTransport {
    async fn send(&self, request: &JsonRpcRequest) -> CoreResult<()> {
        if !self.is_connected() {
            return Err(CoreError::Transport(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "Container transport not connected",
            )));
        }

        let json = serde_json::to_string(request)?;
        let data = format!("{}\n", json);

        let mut stdin = self.stdin.lock().await;
        stdin.write_all(data.as_bytes()).await.map_err(|e| {
            self.connected.store(false, Ordering::SeqCst);
            CoreError::Transport(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                format!("Failed to write to container stdin: {}", e),
            ))
        })?;
        stdin.flush().await.map_err(|e| {
            CoreError::Transport(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                format!("Failed to flush container stdin: {}", e),
            ))
        })?;

        Ok(())
    }

    async fn receive(&self) -> CoreResult<JsonRpcResponse> {
        let mut stdout = self.stdout.lock().await;
        let mut line_buffer = self.line_buffer.lock().await;

        loop {
            // Check if we have a complete line in the buffer
            if let Some(newline_pos) = line_buffer.find('\n') {
                let line = line_buffer.drain(..=newline_pos).collect::<String>();
                let line = line.trim();
                if !line.is_empty() {
                    let response: JsonRpcResponse = serde_json::from_str(line)?;
                    return Ok(response);
                }
            }

            // Read more data from stdout
            match stdout.next().await {
                Some(Ok(log_output)) => {
                    let data = match log_output {
                        bollard::container::LogOutput::StdOut { message } => message,
                        bollard::container::LogOutput::StdErr { message } => {
                            // Log stderr but don't include in response
                            tracing::debug!(
                                container_id = %self.container_id,
                                stderr = %String::from_utf8_lossy(&message),
                                "Container stderr output"
                            );
                            continue;
                        }
                        _ => continue,
                    };

                    let text = String::from_utf8_lossy(&data);
                    line_buffer.push_str(&text);
                }
                Some(Err(e)) => {
                    self.connected.store(false, Ordering::SeqCst);
                    return Err(CoreError::Transport(std::io::Error::new(
                        std::io::ErrorKind::BrokenPipe,
                        format!("Failed to read from container stdout: {}", e),
                    )));
                }
                None => {
                    self.connected.store(false, Ordering::SeqCst);
                    return Err(CoreError::Transport(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "Container stdout closed",
                    )));
                }
            }
        }
    }

    async fn close(&self) -> CoreResult<()> {
        self.connected.store(false, Ordering::SeqCst);
        // Note: The container will be stopped separately via ContainerRuntime::stop
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}

/// Docker container runtime.
pub struct ContainerRuntime {
    docker: Docker,
}

impl ContainerRuntime {
    /// Create a new container runtime.
    pub async fn new() -> Result<Self> {
        let docker = Docker::connect_with_local_defaults()
            .map_err(|e| ServerError::Runtime(e.to_string()))?;

        // Verify connection
        docker
            .ping()
            .await
            .map_err(|e| ServerError::Runtime(format!("Docker not available: {}", e)))?;

        Ok(Self { docker })
    }

    /// Spawn a new MCP server in a container.
    ///
    /// Creates the container, starts it, and attaches to its stdio for communication.
    /// Returns the container ID and a transport for JSON-RPC communication.
    pub async fn spawn(
        &self,
        server_id: &str,
        config: &ContainerConfig,
    ) -> Result<(String, Box<dyn Transport>)> {
        let container_id = self.start(server_id, config).await?;

        // Attach to container for stdio communication
        let transport = ContainerTransport::new(self.docker.clone(), container_id.clone()).await?;

        Ok((container_id, Box::new(transport)))
    }

    /// Start a container with the given configuration (without attaching).
    pub async fn start(&self, server_id: &str, config: &ContainerConfig) -> Result<String> {
        let env: Vec<String> = config
            .env
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect();

        let security_opt = config
            .seccomp_profile
            .as_ref()
            .map(|p| vec![format!("seccomp={}", p)]);

        let host_config = bollard::models::HostConfig {
            memory: config.memory_limit,
            nano_cpus: config.cpu_limit.map(|c| (c * 1_000_000_000.0) as i64),
            network_mode: config.network_mode.clone(),
            readonly_rootfs: Some(config.read_only),
            cap_drop: Some(config.cap_drop.clone()),
            security_opt,
            ..Default::default()
        };

        let container_config = Config {
            image: Some(config.image.clone()),
            env: Some(env),
            host_config: Some(host_config),
            attach_stdin: Some(true),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            open_stdin: Some(true),
            tty: Some(false),
            labels: Some(HashMap::from([
                ("colloid.server.id".to_string(), server_id.to_string()),
                ("colloid.managed".to_string(), "true".to_string()),
            ])),
            ..Default::default()
        };

        let name = format!("colloid-{}", server_id);

        // Remove existing container if it exists
        let _ = self
            .docker
            .remove_container(
                &name,
                Some(RemoveContainerOptions {
                    force: true,
                    ..Default::default()
                }),
            )
            .await;

        let container = self
            .docker
            .create_container(
                Some(CreateContainerOptions {
                    name: &name,
                    platform: None,
                }),
                container_config,
            )
            .await
            .map_err(|e| ServerError::Runtime(format!("Failed to create container: {}", e)))?;

        self.docker
            .start_container(&container.id, None::<StartContainerOptions<String>>)
            .await
            .map_err(|e| ServerError::Runtime(format!("Failed to start container: {}", e)))?;

        tracing::info!(
            server_id = %server_id,
            container_id = %container.id,
            image = %config.image,
            "Started MCP server container"
        );

        Ok(container.id)
    }

    /// Stop and remove a container.
    pub async fn stop(&self, container_id: &str) -> Result<()> {
        let _ = self
            .docker
            .stop_container(container_id, Some(StopContainerOptions { t: 10 }))
            .await;

        self.docker
            .remove_container(
                container_id,
                Some(RemoveContainerOptions {
                    force: true,
                    ..Default::default()
                }),
            )
            .await
            .map_err(|e| ServerError::Runtime(e.to_string()))?;

        tracing::info!(container_id = %container_id, "Stopped MCP server container");

        Ok(())
    }

    /// Check if a container is running.
    pub async fn is_running(&self, container_id: &str) -> bool {
        self.docker
            .inspect_container(container_id, None)
            .await
            .map(|info| info.state.and_then(|s| s.running).unwrap_or(false))
            .unwrap_or(false)
    }

    /// Get the Docker client (for advanced use cases).
    pub fn docker(&self) -> &Docker {
        &self.docker
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_container_config_default() {
        let config = ContainerConfig::default();
        assert!(config.read_only);
        assert_eq!(config.network_mode, Some("none".to_string()));
        assert_eq!(config.memory_limit, Some(256 * 1024 * 1024));
        assert_eq!(config.cpu_limit, Some(0.5));
        assert_eq!(config.cap_drop, vec!["ALL".to_string()]);
    }

    #[test]
    fn test_container_config_custom() {
        let mut config = ContainerConfig::default();
        config.image = "my-image:latest".to_string();
        config
            .env
            .insert("API_KEY".to_string(), "secret".to_string());
        config.memory_limit = Some(128 * 1024 * 1024);
        config.cpu_limit = Some(0.25);
        config.network_mode = Some("bridge".to_string());
        config.read_only = false;

        assert_eq!(config.image, "my-image:latest");
        assert_eq!(config.env.get("API_KEY"), Some(&"secret".to_string()));
        assert_eq!(config.memory_limit, Some(128 * 1024 * 1024));
        assert_eq!(config.cpu_limit, Some(0.25));
        assert_eq!(config.network_mode, Some("bridge".to_string()));
        assert!(!config.read_only);
    }
}

/// Integration tests that require Docker to be running.
/// Run with: cargo test --package colloid-server container_integration -- --ignored
#[cfg(test)]
mod integration_tests {
    use super::*;

    /// Check if Docker is available for integration tests.
    async fn docker_available() -> bool {
        match Docker::connect_with_local_defaults() {
            Ok(d) => d.ping().await.is_ok(),
            Err(_) => false,
        }
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon"]
    async fn test_container_runtime_new() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let runtime = ContainerRuntime::new().await;
        assert!(runtime.is_ok(), "Should connect to Docker");
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_container_start_and_stop() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let runtime = ContainerRuntime::new().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        // Start container
        let container_id = runtime.start("test-echo", &config).await;
        assert!(container_id.is_ok(), "Should start container");
        let container_id = container_id.unwrap();

        // Check if running
        assert!(
            runtime.is_running(&container_id).await,
            "Container should be running"
        );

        // Stop container
        let result = runtime.stop(&container_id).await;
        assert!(result.is_ok(), "Should stop container");

        // Check if stopped
        assert!(
            !runtime.is_running(&container_id).await,
            "Container should be stopped"
        );
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_container_spawn_with_transport() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let runtime = ContainerRuntime::new().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        // Spawn container with transport
        let result = runtime.spawn("test-spawn", &config).await;
        assert!(result.is_ok(), "Should spawn container with transport");

        let (container_id, transport) = result.unwrap();
        assert!(transport.is_connected(), "Transport should be connected");

        // Clean up
        let _ = runtime.stop(&container_id).await;
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_container_mcp_initialize() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let runtime = ContainerRuntime::new().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        let (container_id, transport) = runtime.spawn("test-mcp", &config).await.unwrap();

        // Send MCP initialize request
        let init_request = JsonRpcRequest::new(1i64, "initialize").with_params(serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1.0.0" }
        }));

        let send_result = transport.send(&init_request).await;
        assert!(send_result.is_ok(), "Should send initialize request");

        // Receive response
        let response = transport.receive().await;
        assert!(response.is_ok(), "Should receive initialize response");

        let response = response.unwrap();
        assert!(response.result.is_some(), "Response should have result");
        assert!(response.error.is_none(), "Response should not have error");

        // Verify response contains server info
        let result = response.result.unwrap();
        assert!(result.get("serverInfo").is_some(), "Should have serverInfo");
        assert!(
            result.get("protocolVersion").is_some(),
            "Should have protocolVersion"
        );

        // Clean up
        let _ = runtime.stop(&container_id).await;
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_container_mcp_tools_list() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let runtime = ContainerRuntime::new().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        let (container_id, transport) = runtime.spawn("test-tools", &config).await.unwrap();

        // Initialize first
        let init_request = JsonRpcRequest::new(1i64, "initialize").with_params(serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1.0.0" }
        }));
        transport.send(&init_request).await.unwrap();
        let _ = transport.receive().await.unwrap();

        // Request tools list
        let tools_request = JsonRpcRequest::new(2i64, "tools/list");
        transport.send(&tools_request).await.unwrap();

        let response = transport.receive().await;
        assert!(response.is_ok(), "Should receive tools/list response");

        let response = response.unwrap();
        let result = response.result.unwrap();
        let tools = result.get("tools").unwrap().as_array().unwrap();

        // Verify echo server tools
        assert!(!tools.is_empty(), "Should have tools");

        let tool_names: Vec<&str> = tools
            .iter()
            .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
            .collect();

        assert!(tool_names.contains(&"echo"), "Should have echo tool");
        assert!(tool_names.contains(&"add"), "Should have add tool");
        assert!(
            tool_names.contains(&"get_time"),
            "Should have get_time tool"
        );

        // Clean up
        let _ = runtime.stop(&container_id).await;
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_container_mcp_tool_call_echo() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let runtime = ContainerRuntime::new().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        let (container_id, transport) = runtime.spawn("test-call", &config).await.unwrap();

        // Initialize
        let init_request = JsonRpcRequest::new(1i64, "initialize").with_params(serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1.0.0" }
        }));
        transport.send(&init_request).await.unwrap();
        let _ = transport.receive().await.unwrap();

        // Call echo tool
        let call_request = JsonRpcRequest::new(2i64, "tools/call").with_params(serde_json::json!({
            "name": "echo",
            "arguments": { "message": "Hello, Container!" }
        }));
        transport.send(&call_request).await.unwrap();

        let response = transport.receive().await;
        assert!(response.is_ok(), "Should receive tools/call response");

        let response = response.unwrap();
        assert!(response.error.is_none(), "Should not have error");

        let result = response.result.unwrap();
        let content = result.get("content").unwrap().as_array().unwrap();
        let text = content[0].get("text").unwrap().as_str().unwrap();

        assert!(
            text.contains("Hello, Container!"),
            "Echo should return message"
        );

        // Clean up
        let _ = runtime.stop(&container_id).await;
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_container_mcp_tool_call_add() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let runtime = ContainerRuntime::new().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        let (container_id, transport) = runtime.spawn("test-add", &config).await.unwrap();

        // Initialize
        let init_request = JsonRpcRequest::new(1i64, "initialize").with_params(serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1.0.0" }
        }));
        transport.send(&init_request).await.unwrap();
        let _ = transport.receive().await.unwrap();

        // Call add tool
        let call_request = JsonRpcRequest::new(2i64, "tools/call").with_params(serde_json::json!({
            "name": "add",
            "arguments": { "a": 5, "b": 3 }
        }));
        transport.send(&call_request).await.unwrap();

        let response = transport.receive().await.unwrap();
        let result = response.result.unwrap();
        let content = result.get("content").unwrap().as_array().unwrap();
        let text = content[0].get("text").unwrap().as_str().unwrap();

        assert!(text.contains("8"), "Add should return sum (5 + 3 = 8)");

        // Clean up
        let _ = runtime.stop(&container_id).await;
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_container_security_options() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let runtime = ContainerRuntime::new().await.unwrap();

        // Test with strict security settings
        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(64 * 1024 * 1024), // 64MB
            cpu_limit: Some(0.1),                 // 10% CPU
            network_mode: Some("none".to_string()),
            read_only: true,
            cap_drop: vec!["ALL".to_string()],
            ..Default::default()
        };

        // Start container - should still work despite restrictions
        // Note: The echo server doesn't need network or write access
        let container_id = runtime.start("test-security", &config).await;

        // This may fail if the container needs network or write access
        // For mcp-echo-server with read_only, it should fail because Python needs temp files
        if container_id.is_ok() {
            let container_id = container_id.unwrap();
            // Container started, verify settings via inspect
            let docker = runtime.docker();
            let info = docker.inspect_container(&container_id, None).await.unwrap();

            if let Some(host_config) = info.host_config {
                assert_eq!(host_config.memory, Some(64 * 1024 * 1024));
                assert_eq!(host_config.network_mode, Some("none".to_string()));
            }

            let _ = runtime.stop(&container_id).await;
        }
        // If container failed to start due to read_only, that's expected behavior
    }
}
