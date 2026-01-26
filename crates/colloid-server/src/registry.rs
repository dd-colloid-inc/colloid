//! Server registry for managing MCP servers.

use std::sync::Arc;

use colloid_core::{JsonRpcRequest, Transport};
use dashmap::DashMap;
use tokio::process::Child;
use tokio::sync::RwLock;

use crate::runtime::{
    ContainerConfig, ContainerRuntime, ProcessConfig, ProcessRuntime, RemoteConfig, RemoteRuntime,
};
use crate::Result;

/// Runtime type for a server.
#[derive(Debug, Clone)]
pub enum RuntimeType {
    /// Process-based runtime (stdio).
    Process(ProcessConfig),
    /// Container-based runtime (Docker).
    Container(ContainerConfig),
    /// Remote HTTP runtime.
    Remote(RemoteConfig),
}

/// Handle to manage a running server.
pub enum ServerHandle {
    /// Process handle.
    Process(Child),
    /// Container ID.
    Container(String),
    /// Remote (no handle needed).
    Remote,
}

/// Registered server instance.
pub struct ServerInstance {
    pub id: String,
    pub runtime_type: RuntimeType,
    pub handle: ServerHandle,
    pub transport: Box<dyn Transport>,
}

/// Registry for managing MCP server instances.
pub struct ServerRegistry {
    servers: DashMap<String, Arc<ServerInstance>>,
    process_runtime: ProcessRuntime,
    container_runtime: RwLock<Option<ContainerRuntime>>,
    remote_runtime: RemoteRuntime,
}

impl ServerRegistry {
    pub fn new() -> Self {
        Self {
            servers: DashMap::new(),
            process_runtime: ProcessRuntime::new(),
            container_runtime: RwLock::new(None),
            remote_runtime: RemoteRuntime::new(),
        }
    }

    /// Initialize container runtime (optional, call if container support needed).
    pub async fn init_container_runtime(&self) -> Result<()> {
        let runtime = ContainerRuntime::new().await?;
        let mut container_rt = self.container_runtime.write().await;
        *container_rt = Some(runtime);
        tracing::info!("Container runtime initialized");
        Ok(())
    }

    /// Register and start a new server using any runtime type.
    pub async fn register_with_runtime(
        &self,
        id: String,
        runtime_type: RuntimeType,
    ) -> Result<Arc<ServerInstance>> {
        let (handle, transport): (ServerHandle, Box<dyn Transport>) = match &runtime_type {
            RuntimeType::Process(config) => {
                let (process, transport) = self.process_runtime.spawn(config).await?;
                (ServerHandle::Process(process), transport)
            }
            RuntimeType::Container(config) => {
                let container_rt = self.container_runtime.read().await;
                let runtime = container_rt.as_ref().ok_or_else(|| {
                    crate::ServerError::Runtime(
                        "Container runtime not initialized. Call init_container_runtime() first."
                            .to_string(),
                    )
                })?;
                let (container_id, transport) = runtime.spawn(&id, config).await?;
                (ServerHandle::Container(container_id), transport)
            }
            RuntimeType::Remote(config) => {
                let transport = self.remote_runtime.connect(config).await?;
                (ServerHandle::Remote, transport)
            }
        };

        // Initialize the MCP server
        let init_request = JsonRpcRequest::new(1i64, "initialize").with_params(serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "colloid", "version": env!("CARGO_PKG_VERSION") }
        }));

        transport.send(&init_request).await?;
        let _init_response = transport.receive().await?;

        // Send initialized notification (required by MCP protocol)
        let initialized_notification =
            JsonRpcRequest::new_notification("notifications/initialized");
        transport.send(&initialized_notification).await?;

        let instance = Arc::new(ServerInstance {
            id: id.clone(),
            runtime_type,
            handle,
            transport,
        });

        self.servers.insert(id, instance.clone());
        Ok(instance)
    }

    /// Register and start a new server with process runtime (backwards compatible).
    pub async fn register(&self, id: String, config: ProcessConfig) -> Result<Arc<ServerInstance>> {
        self.register_with_runtime(id, RuntimeType::Process(config))
            .await
    }

    /// Register and start a new server with container runtime.
    pub async fn register_container(
        &self,
        id: String,
        config: ContainerConfig,
    ) -> Result<Arc<ServerInstance>> {
        self.register_with_runtime(id, RuntimeType::Container(config))
            .await
    }

    /// Register and connect to a remote server.
    pub async fn register_remote(
        &self,
        id: String,
        config: RemoteConfig,
    ) -> Result<Arc<ServerInstance>> {
        self.register_with_runtime(id, RuntimeType::Remote(config))
            .await
    }

    /// Get a server by ID.
    pub fn get(&self, id: &str) -> Option<Arc<ServerInstance>> {
        self.servers.get(id).map(|entry| entry.value().clone())
    }

    /// List all server IDs.
    pub fn list(&self) -> Vec<String> {
        self.servers.iter().map(|s| s.key().clone()).collect()
    }

    /// Remove a server and stop it if needed.
    pub async fn remove(&self, id: &str) -> Option<Arc<ServerInstance>> {
        if let Some((_, instance)) = self.servers.remove(id) {
            // Clean up based on runtime type
            match &instance.handle {
                ServerHandle::Container(container_id) => {
                    if let Some(runtime) = self.container_runtime.read().await.as_ref() {
                        if let Err(e) = runtime.stop(container_id).await {
                            tracing::warn!(
                                container_id = %container_id,
                                error = %e,
                                "Failed to stop container"
                            );
                        }
                    }
                }
                ServerHandle::Process(_) => {
                    // Process will be killed when dropped
                }
                ServerHandle::Remote => {
                    // No cleanup needed
                }
            }
            Some(instance)
        } else {
            None
        }
    }
}

impl Default for ServerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_registry_new() {
        let registry = ServerRegistry::new();
        assert!(registry.list().is_empty());
    }

    #[test]
    fn test_runtime_type_debug() {
        let process_rt = RuntimeType::Process(ProcessConfig {
            command: "test".to_string(),
            args: vec![],
            env: std::collections::HashMap::new(),
        });
        let debug_str = format!("{:?}", process_rt);
        assert!(debug_str.contains("Process"));
    }
}

/// Integration tests for ServerRegistry with container runtime.
/// Run with: cargo test --package colloid-server registry_integration -- --ignored
#[cfg(test)]
mod integration_tests {
    use super::*;
    use bollard::Docker;

    async fn docker_available() -> bool {
        match Docker::connect_with_local_defaults() {
            Ok(d) => d.ping().await.is_ok(),
            Err(_) => false,
        }
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon"]
    async fn test_registry_init_container_runtime() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let registry = ServerRegistry::new();
        let result = registry.init_container_runtime().await;
        assert!(result.is_ok(), "Should initialize container runtime");
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_registry_register_container() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let registry = ServerRegistry::new();
        registry.init_container_runtime().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        let result = registry
            .register_container("test-registry".to_string(), config)
            .await;
        assert!(result.is_ok(), "Should register container server");

        let instance = result.unwrap();
        assert_eq!(instance.id, "test-registry");

        // Verify server is listed
        let servers = registry.list();
        assert!(servers.contains(&"test-registry".to_string()));

        // Get server
        let server = registry.get("test-registry");
        assert!(server.is_some());

        // Clean up
        let _ = registry.remove("test-registry").await;
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_registry_remove_container() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let registry = ServerRegistry::new();
        registry.init_container_runtime().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        // Register
        registry
            .register_container("test-remove".to_string(), config)
            .await
            .unwrap();

        // Verify registered
        assert!(registry.get("test-remove").is_some());

        // Remove
        let removed = registry.remove("test-remove").await;
        assert!(removed.is_some());

        // Verify removed
        assert!(registry.get("test-remove").is_none());
        assert!(!registry.list().contains(&"test-remove".to_string()));
    }

    #[tokio::test]
    #[ignore = "requires Docker daemon and mcp-echo-server image"]
    async fn test_registry_mcp_communication() {
        if !docker_available().await {
            eprintln!("Skipping test: Docker not available");
            return;
        }

        let registry = ServerRegistry::new();
        registry.init_container_runtime().await.unwrap();

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            memory_limit: Some(128 * 1024 * 1024),
            cpu_limit: Some(0.25),
            network_mode: Some("bridge".to_string()),
            read_only: false,
            ..Default::default()
        };

        let instance = registry
            .register_container("test-mcp-comm".to_string(), config)
            .await
            .unwrap();

        // Server should already be initialized by register_container
        // Try listing tools
        let tools_request = colloid_core::JsonRpcRequest::new(2i64, "tools/list");
        instance.transport.send(&tools_request).await.unwrap();

        let response = instance.transport.receive().await.unwrap();
        assert!(response.result.is_some());

        let result = response.result.unwrap();
        let tools = result.get("tools").unwrap().as_array().unwrap();
        assert!(!tools.is_empty());

        // Clean up
        let _ = registry.remove("test-mcp-comm").await;
    }

    #[tokio::test]
    async fn test_registry_container_runtime_not_initialized() {
        let registry = ServerRegistry::new();
        // Don't initialize container runtime

        let config = ContainerConfig {
            image: "mcp-echo-server:latest".to_string(),
            ..Default::default()
        };

        let result = registry
            .register_container("test-no-init".to_string(), config)
            .await;

        assert!(result.is_err(), "Should fail without container runtime");
        // Match on error to avoid Debug requirement on ServerInstance
        match result {
            Ok(_) => panic!("Should have failed"),
            Err(e) => {
                assert!(
                    e.to_string().contains("not initialized"),
                    "Error should mention runtime not initialized, got: {}",
                    e
                );
            }
        }
    }
}
