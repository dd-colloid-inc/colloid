//! Server registry for managing MCP servers.

use std::sync::Arc;

use colloid_core::{JsonRpcRequest, Transport};
use dashmap::DashMap;
use tokio::process::Child;

use crate::runtime::{ProcessConfig, ProcessRuntime};
use crate::Result;

/// Registered server instance.
pub struct ServerInstance {
    pub id: String,
    pub config: ProcessConfig,
    pub process: Child,
    pub transport: Box<dyn Transport>,
}

/// Registry for managing MCP server instances.
pub struct ServerRegistry {
    servers: DashMap<String, Arc<ServerInstance>>,
    runtime: ProcessRuntime,
}

impl ServerRegistry {
    pub fn new() -> Self {
        Self {
            servers: DashMap::new(),
            runtime: ProcessRuntime::new(),
        }
    }

    /// Register and start a new server, then initialize it.
    pub async fn register(&self, id: String, config: ProcessConfig) -> Result<Arc<ServerInstance>> {
        let (process, transport) = self.runtime.spawn(&config).await?;

        // Initialize the MCP server
        let init_request = JsonRpcRequest::new(
            1i64,
            "initialize",
        ).with_params(serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "colloid", "version": env!("CARGO_PKG_VERSION") }
        }));

        transport.send(&init_request).await?;
        let _init_response = transport.receive().await?;

        let instance = Arc::new(ServerInstance {
            id: id.clone(),
            config,
            process,
            transport,
        });

        self.servers.insert(id, instance.clone());
        Ok(instance)
    }

    /// Get a server by ID.
    pub fn get(&self, id: &str) -> Option<Arc<ServerInstance>> {
        self.servers.get(id).map(|s| s.clone())
    }

    /// List all server IDs.
    pub fn list(&self) -> Vec<String> {
        self.servers.iter().map(|s| s.key().clone()).collect()
    }

    /// Remove a server.
    pub fn remove(&self, id: &str) -> Option<Arc<ServerInstance>> {
        self.servers.remove(id).map(|(_, s)| s)
    }
}

impl Default for ServerRegistry {
    fn default() -> Self {
        Self::new()
    }
}
