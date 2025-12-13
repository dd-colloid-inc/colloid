//! Docker container runtime for MCP servers.

use std::collections::HashMap;

use bollard::container::{
    Config, CreateContainerOptions, RemoveContainerOptions, StartContainerOptions,
    StopContainerOptions,
};
use bollard::Docker;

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

    /// Start a container with the given configuration.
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
            .map_err(|e| ServerError::Runtime(e.to_string()))?;

        self.docker
            .start_container(&container.id, None::<StartContainerOptions<String>>)
            .await
            .map_err(|e| ServerError::Runtime(e.to_string()))?;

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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_container_config_default() {
        let config = ContainerConfig::default();
        assert!(config.read_only);
        assert_eq!(config.network_mode, Some("none".to_string()));
    }
}
