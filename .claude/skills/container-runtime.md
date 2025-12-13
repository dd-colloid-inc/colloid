# Container Runtime Skill

Expert knowledge for implementing container isolation in Colloid.

> Related: [ARCHITECTURE.md](../../ARCHITECTURE.md#container-isolation) | [CLAUDE.md](../../CLAUDE.md#container-runtime) | [INDEX.md](../../INDEX.md)

## Overview

Container runtime provides secure isolation for MCP servers using Docker containers with security hardening.

## Container Configuration

```rust
// colloid-server/src/runtime/container.rs

use bollard::{
    container::{Config, CreateContainerOptions, StartContainerOptions, RemoveContainerOptions},
    Docker,
    exec::{CreateExecOptions, StartExecResults},
};

pub struct ContainerRuntime {
    docker: Docker,
    config: ContainerRuntimeConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContainerRuntimeConfig {
    /// Socket path or TCP address
    pub docker_host: Option<String>,
    /// Default security settings
    pub default_security: ContainerSecurity,
    /// Default resource limits
    pub default_resources: ContainerResources,
    /// Image pull policy
    pub pull_policy: PullPolicy,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContainerSecurity {
    /// Network mode: none, host, bridge, or custom network name
    pub network_mode: NetworkMode,
    /// Make root filesystem read-only
    pub read_only: bool,
    /// Capabilities to drop (default: ALL)
    pub cap_drop: Vec<String>,
    /// Capabilities to add (use sparingly)
    pub cap_add: Vec<String>,
    /// Seccomp profile path or "unconfined"
    pub seccomp_profile: Option<String>,
    /// User to run as (e.g., "1000:1000")
    pub user: Option<String>,
    /// Enable user namespace remapping
    pub userns_mode: Option<String>,
    /// Disable privileged mode (always true)
    pub privileged: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContainerResources {
    /// Memory limit (e.g., "256Mi", "1Gi")
    pub memory: Option<String>,
    /// CPU limit (e.g., "0.5", "2")
    pub cpu: Option<String>,
    /// Memory swap limit
    pub memory_swap: Option<String>,
    /// CPU shares (relative weight)
    pub cpu_shares: Option<i64>,
    /// Pids limit
    pub pids_limit: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkMode {
    None,
    Host,
    Bridge,
    Custom(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PullPolicy {
    Always,
    IfNotPresent,
    Never,
}
```

## Server Configuration

```yaml
# config/servers.yaml

servers:
  - id: github
    runtime:
      type: container
      image: "ghcr.io/modelcontextprotocol/server-github:latest"

      security:
        network_mode: bridge
        read_only: true
        cap_drop: ["ALL"]
        seccomp_profile: "strict"
        user: "1000:1000"

      resources:
        memory: "256Mi"
        cpu: "0.5"
        pids_limit: 100

      env_from_secrets:
        GITHUB_TOKEN: "secrets/github-token"

      volumes:
        - type: tmpfs
          target: /tmp
          options:
            size: "64Mi"

  - id: filesystem
    runtime:
      type: container
      image: "ghcr.io/modelcontextprotocol/server-filesystem:latest"

      security:
        network_mode: none
        read_only: false  # Needs write access
        cap_drop: ["ALL"]

      resources:
        memory: "128Mi"
        cpu: "0.25"

      volumes:
        - type: bind
          source: "/workspace"
          target: "/workspace"
          read_only: false
```

## Container Lifecycle

```rust
impl ContainerRuntime {
    pub async fn new(config: ContainerRuntimeConfig) -> Result<Self> {
        let docker = match &config.docker_host {
            Some(host) => Docker::connect_with_socket(host, 120, API_DEFAULT_VERSION)?,
            None => Docker::connect_with_local_defaults()?,
        };

        // Verify connection
        docker.ping().await?;

        Ok(Self { docker, config })
    }

    pub async fn start_server(
        &self,
        server_id: &str,
        server_config: &ServerConfig,
        secrets: &SecretStore,
    ) -> Result<ContainerHandle> {
        let container_config = &server_config.runtime.container;

        // Pull image if needed
        self.pull_image_if_needed(&container_config.image).await?;

        // Resolve secrets to environment variables
        let env = self.resolve_secrets(
            &container_config.env_from_secrets,
            secrets,
        ).await?;

        // Build container configuration
        let config = self.build_container_config(server_id, container_config, env)?;

        // Create container
        let container = self.docker
            .create_container(
                Some(CreateContainerOptions {
                    name: format!("mcp-{}", server_id),
                    platform: None,
                }),
                config,
            )
            .await?;

        // Start container
        self.docker
            .start_container(&container.id, None::<StartContainerOptions<String>>)
            .await?;

        // Create transport for stdio communication
        let transport = ContainerTransport::new(
            self.docker.clone(),
            container.id.clone(),
        ).await?;

        Ok(ContainerHandle {
            id: container.id,
            transport: Box::new(transport),
        })
    }

    fn build_container_config(
        &self,
        server_id: &str,
        config: &ContainerServerConfig,
        env: Vec<String>,
    ) -> Result<Config<String>> {
        let security = config.security.as_ref()
            .unwrap_or(&self.config.default_security);
        let resources = config.resources.as_ref()
            .unwrap_or(&self.config.default_resources);

        let host_config = bollard::models::HostConfig {
            // Network
            network_mode: Some(security.network_mode.to_string()),

            // Security
            read_only_rootfs: Some(security.read_only),
            cap_drop: Some(security.cap_drop.clone()),
            cap_add: if security.cap_add.is_empty() {
                None
            } else {
                Some(security.cap_add.clone())
            },
            security_opt: security.seccomp_profile.as_ref()
                .map(|p| vec![format!("seccomp={}", p)]),
            privileged: Some(false), // Always false

            // Resources
            memory: resources.memory.as_ref()
                .map(|m| parse_memory(m))
                .transpose()?,
            nano_cpus: resources.cpu.as_ref()
                .map(|c| parse_cpu(c))
                .transpose()?,
            memory_swap: resources.memory_swap.as_ref()
                .map(|m| parse_memory(m))
                .transpose()?,
            pids_limit: resources.pids_limit,

            // Volumes
            mounts: self.build_mounts(&config.volumes)?,

            // Auto-remove on stop (optional)
            auto_remove: Some(true),

            ..Default::default()
        };

        Ok(Config {
            image: Some(config.image.clone()),
            env: Some(env),
            user: security.user.clone(),
            host_config: Some(host_config),
            labels: Some(HashMap::from([
                ("mcp.server.id".to_string(), server_id.to_string()),
                ("mcp.gateway.managed".to_string(), "true".to_string()),
            ])),
            // Attach stdin/stdout for MCP protocol
            attach_stdin: Some(true),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            open_stdin: Some(true),
            stdin_once: Some(false),
            tty: Some(false),
            ..Default::default()
        })
    }

    pub async fn stop_server(&self, container_id: &str) -> Result<()> {
        // Stop with timeout
        self.docker
            .stop_container(container_id, Some(StopContainerOptions { t: 10 }))
            .await?;

        // Remove container
        self.docker
            .remove_container(
                container_id,
                Some(RemoveContainerOptions {
                    force: true,
                    ..Default::default()
                }),
            )
            .await?;

        Ok(())
    }
}
```

## Container Transport

```rust
// colloid-server/src/runtime/container_transport.rs

pub struct ContainerTransport {
    docker: Docker,
    container_id: String,
    stdin_tx: mpsc::Sender<Bytes>,
    stdout_rx: mpsc::Receiver<Bytes>,
}

impl ContainerTransport {
    pub async fn new(docker: Docker, container_id: String) -> Result<Self> {
        // Attach to container
        let attach_options = AttachContainerOptions::<String> {
            stdin: Some(true),
            stdout: Some(true),
            stderr: Some(true),
            stream: Some(true),
            ..Default::default()
        };

        let AttachContainerResults { output, input } = docker
            .attach_container(&container_id, Some(attach_options))
            .await?;

        let (stdin_tx, stdin_rx) = mpsc::channel(100);
        let (stdout_tx, stdout_rx) = mpsc::channel(100);

        // Spawn input handler
        tokio::spawn(async move {
            let mut input = input;
            let mut stdin_rx = stdin_rx;
            while let Some(data) = stdin_rx.recv().await {
                if input.write_all(&data).await.is_err() {
                    break;
                }
            }
        });

        // Spawn output handler
        tokio::spawn(async move {
            let mut output = output;
            while let Some(result) = output.next().await {
                match result {
                    Ok(LogOutput::StdOut { message }) => {
                        let _ = stdout_tx.send(message).await;
                    }
                    Ok(LogOutput::StdErr { message }) => {
                        // Log stderr but don't forward to client
                        tracing::warn!(
                            container_id = %container_id,
                            "stderr: {}",
                            String::from_utf8_lossy(&message)
                        );
                    }
                    Err(e) => {
                        tracing::error!("Container output error: {}", e);
                        break;
                    }
                    _ => {}
                }
            }
        });

        Ok(Self {
            docker,
            container_id,
            stdin_tx,
            stdout_rx,
        })
    }
}

#[async_trait]
impl Transport for ContainerTransport {
    async fn send(&self, message: &JsonRpcMessage) -> Result<()> {
        let json = serde_json::to_string(message)?;
        let data = Bytes::from(format!("{}\n", json));
        self.stdin_tx.send(data).await
            .map_err(|_| CoreError::TransportClosed)?;
        Ok(())
    }

    async fn receive(&self) -> Result<JsonRpcMessage> {
        let data = self.stdout_rx.recv().await
            .ok_or(CoreError::TransportClosed)?;
        let message = serde_json::from_slice(&data)?;
        Ok(message)
    }

    async fn close(&self) -> Result<()> {
        // Container will be stopped by ContainerRuntime::stop_server
        Ok(())
    }

    fn is_connected(&self) -> bool {
        !self.stdin_tx.is_closed()
    }
}
```

## Security Profiles

```json
// config/seccomp/strict.json
{
  "defaultAction": "SCMP_ACT_ERRNO",
  "architectures": ["SCMP_ARCH_X86_64", "SCMP_ARCH_AARCH64"],
  "syscalls": [
    {
      "names": [
        "read", "write", "close", "fstat", "lseek", "mmap", "mprotect",
        "munmap", "brk", "rt_sigaction", "rt_sigprocmask", "ioctl",
        "access", "pipe", "select", "sched_yield", "mremap", "msync",
        "mincore", "madvise", "dup", "dup2", "nanosleep", "getpid",
        "socket", "connect", "sendto", "recvfrom", "sendmsg", "recvmsg",
        "shutdown", "bind", "listen", "getsockname", "getpeername",
        "setsockopt", "getsockopt", "clone", "fork", "vfork", "execve",
        "exit", "wait4", "kill", "fcntl", "flock", "fsync", "fdatasync",
        "truncate", "ftruncate", "getdents", "getcwd", "chdir", "mkdir",
        "rmdir", "creat", "link", "unlink", "symlink", "readlink",
        "chmod", "fchmod", "chown", "fchown", "umask", "gettimeofday",
        "getrlimit", "getuid", "getgid", "geteuid", "getegid", "setuid",
        "setgid", "getgroups", "setgroups", "uname", "arch_prctl",
        "futex", "set_tid_address", "clock_gettime", "clock_nanosleep",
        "exit_group", "epoll_wait", "epoll_ctl", "epoll_create1",
        "openat", "newfstatat", "readlinkat", "faccessat", "pread64",
        "pwrite64", "getrandom", "memfd_create", "copy_file_range",
        "statx", "io_uring_setup", "io_uring_enter", "io_uring_register"
      ],
      "action": "SCMP_ACT_ALLOW"
    }
  ]
}
```

## Health Checking

```rust
impl ContainerRuntime {
    pub async fn health_check(&self, container_id: &str) -> Result<HealthStatus> {
        // Check if container is running
        let inspect = self.docker
            .inspect_container(container_id, None)
            .await?;

        let state = inspect.state.ok_or(ServerError::ContainerNotFound)?;

        if !state.running.unwrap_or(false) {
            return Ok(HealthStatus::Unhealthy {
                reason: format!(
                    "Container not running: {:?}",
                    state.status
                ),
            });
        }

        // Check exit code if stopped
        if let Some(exit_code) = state.exit_code {
            if exit_code != 0 {
                return Ok(HealthStatus::Unhealthy {
                    reason: format!("Container exited with code: {}", exit_code),
                });
            }
        }

        // Check OOM killed
        if state.oom_killed.unwrap_or(false) {
            return Ok(HealthStatus::Unhealthy {
                reason: "Container was OOM killed".to_string(),
            });
        }

        Ok(HealthStatus::Healthy)
    }

    pub async fn get_logs(&self, container_id: &str, tail: usize) -> Result<String> {
        let options = LogsOptions::<String> {
            stdout: true,
            stderr: true,
            tail: tail.to_string(),
            ..Default::default()
        };

        let logs: Vec<_> = self.docker
            .logs(container_id, Some(options))
            .try_collect()
            .await?;

        Ok(logs.into_iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join("\n"))
    }
}
```

## Cleanup

```rust
impl ContainerRuntime {
    /// Clean up orphaned containers from previous runs
    pub async fn cleanup_orphaned(&self) -> Result<()> {
        let filters = HashMap::from([
            ("label".to_string(), vec!["mcp.gateway.managed=true".to_string()]),
        ]);

        let containers = self.docker
            .list_containers(Some(ListContainersOptions {
                all: true,
                filters,
                ..Default::default()
            }))
            .await?;

        for container in containers {
            if let Some(id) = container.id {
                tracing::info!(container_id = %id, "Cleaning up orphaned container");
                let _ = self.stop_server(&id).await;
            }
        }

        Ok(())
    }
}
```

## Testing

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use testcontainers::*;

    #[tokio::test]
    async fn test_container_lifecycle() {
        let runtime = ContainerRuntime::new(ContainerRuntimeConfig::default())
            .await
            .unwrap();

        let config = ServerConfig {
            id: "test".to_string(),
            runtime: RuntimeConfig::Container(ContainerServerConfig {
                image: "alpine:latest".to_string(),
                security: Some(ContainerSecurity {
                    network_mode: NetworkMode::None,
                    read_only: true,
                    ..Default::default()
                }),
                ..Default::default()
            }),
        };

        let secrets = SecretStore::new_empty();
        let handle = runtime.start_server("test", &config, &secrets).await.unwrap();

        // Verify running
        let health = runtime.health_check(&handle.id).await.unwrap();
        assert!(matches!(health, HealthStatus::Healthy));

        // Stop
        runtime.stop_server(&handle.id).await.unwrap();
    }
}
```
