# MCP Server Runtimes

Colloid supports multiple runtime types for executing MCP servers with different isolation levels and deployment scenarios.

## Overview

| Runtime | Isolation | Network | Filesystem | Use Case |
|---------|-----------|---------|------------|----------|
| [Process](#process-runtime) | None | Full | Full | Development, trusted servers |
| [Container](#container-runtime) | High | Configurable | Read-only | Production, untrusted servers |
| [Remote](#remote-runtime) | N/A | N/A | N/A | External MCP servers |

---

## Process Runtime

Spawns MCP servers as local child processes communicating via stdio (stdin/stdout).

### How It Works

```
┌─────────────────────────────────────────────────────────────────────┐
│                        Colloid Gateway (Rust)                        │
│                                                                      │
│  1. Read config.yaml                                                 │
│  2. tokio::process::Command::new("npx")                             │
│  3. .args(["-y", "@modelcontextprotocol/server-github"])            │
│  4. .stdin(Stdio::piped())                                          │
│  5. .stdout(Stdio::piped())                                         │
│  6. .spawn()                                                         │
│                                                                      │
│  ┌────────────────────────────────────────────────────────────────┐ │
│  │                    StdioTransport                               │ │
│  │                                                                 │ │
│  │   send():    stdin.write_all(json + "\n")                       │ │
│  │   receive(): stdout.read_line() → parse JSON                    │ │
│  └────────────────────────────────────────────────────────────────┘ │
└───────────────────────────────────┬─────────────────────────────────┘
                                    │ stdin/stdout pipes
                                    ▼
┌─────────────────────────────────────────────────────────────────────┐
│                     MCP Server Process (Node.js)                     │
│                                                                      │
│   process.stdin  ← receives JSON-RPC requests                        │
│   process.stdout → sends JSON-RPC responses                          │
│                                                                      │
│   @modelcontextprotocol/server-github                               │
└─────────────────────────────────────────────────────────────────────┘
```

### Configuration

```yaml
servers:
  # Using npx (auto-downloads package)
  - id: github
    command: npx
    args:
      - "-y"
      - "@modelcontextprotocol/server-github"
    env:
      GITHUB_TOKEN: "ghp_xxxxxxxxxxxx"

  # Using globally installed package
  - id: filesystem
    command: mcp-server-filesystem
    args:
      - "/workspace"

  # Using custom binary
  - id: custom
    command: /usr/local/bin/my-mcp-server
    args:
      - "--config"
      - "/etc/mcp/config.json"
    env:
      API_KEY: "secret123"
```

### NPX Auto-Download

When using `npx -y`, the package is automatically downloaded:

```
npx -y @modelcontextprotocol/server-github
     │
     └── "-y" = auto-confirm install

Downloaded to: ~/.npm/_npx/<hash>/node_modules/
```

### Rust Implementation

```rust
// crates/colloid-server/src/runtime/process.rs

pub async fn spawn(&self, config: &ProcessConfig) -> Result<(Child, Box<dyn Transport>)> {
    let mut cmd = Command::new(&config.command);
    cmd.args(&config.args)
       .envs(&config.env)
       .stdin(Stdio::piped())
       .stdout(Stdio::piped())
       .stderr(Stdio::null());

    let mut child = cmd.spawn()?;
    
    let stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    
    let transport = Box::new(StdioTransport::new(stdin, stdout));
    Ok((child, transport))
}
```

### Characteristics

| Aspect | Description |
|--------|-------------|
| Startup | Fast (~100ms for npx cached, ~2s first run) |
| Isolation | None - runs with same permissions as Colloid |
| Network | Full access to host network |
| Filesystem | Full access to host filesystem |
| Resources | No limits - can consume all host resources |
| Dependencies | Requires Node.js/npx for npm packages |

### When to Use

- ✅ Development and testing
- ✅ Trusted first-party MCP servers
- ✅ Simple deployments
- ❌ Untrusted third-party servers
- ❌ Multi-tenant environments
- ❌ Production with strict security requirements

---

## Container Runtime

Runs MCP servers in isolated Docker containers with configurable security restrictions.

### How It Works

```
┌─────────────────────────────────────────────────────────────────────┐
│                        Colloid Gateway (Rust)                        │
│                                                                      │
│  ┌────────────────────────────────────────────────────────────────┐ │
│  │                    ContainerRuntime                             │ │
│  │                                                                 │ │
│  │   bollard::Docker::connect_with_local_defaults()               │ │
│  │   docker.create_container(config)                               │ │
│  │   docker.start_container(id)                                    │ │
│  │   docker.attach_container(stdin/stdout)                         │ │
│  └────────────────────────────────────────────────────────────────┘ │
└───────────────────────────────────┬─────────────────────────────────┘
                                    │ Docker API
                                    ▼
┌═════════════════════════════════════════════════════════════════════┐
║                      ISOLATION BOUNDARY                              ║
┌─────────────────────────────────────────────────────────────────────┐
│                     Docker Container                                 │
│                                                                      │
│  Security Restrictions:                                              │
│  ┌────────────────────────────────────────────────────────────────┐ │
│  │  network_mode: none     │ ❌ No network access                  │ │
│  │  read_only: true        │ ❌ Cannot write to filesystem         │ │
│  │  cap_drop: ALL          │ ❌ No Linux capabilities              │ │
│  │  memory: 256MB          │ ❌ Limited RAM                        │ │
│  │  cpu: 0.5               │ ❌ Limited CPU (half core)            │ │
│  │  seccomp: strict        │ ❌ Limited syscalls                   │ │
│  └────────────────────────────────────────────────────────────────┘ │
│                                                                      │
│  ┌────────────────────────────────────────────────────────────────┐ │
│  │                    MCP Server                                   │ │
│  │         ghcr.io/modelcontextprotocol/server-github             │ │
│  └────────────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────────────┘
```

### Configuration

```yaml
servers:
  - id: github-isolated
    runtime:
      type: container
      image: "ghcr.io/modelcontextprotocol/server-github:latest"

      # Resource limits
      memory_limit: 268435456     # 256MB in bytes
      cpu_limit: 0.5              # 50% of one CPU core

      # Security options
      network_mode: none          # none | bridge | host
      read_only: true             # Read-only root filesystem
      seccomp_profile: strict     # Seccomp profile path
      cap_drop:                   # Linux capabilities to drop
        - ALL

    env:
      GITHUB_TOKEN: "ghp_xxxxxxxxxxxx"
```

### Simple Example

```yaml
servers:
  # Echo server for testing
  - id: echo
    runtime:
      type: container
      image: mcp-echo-server:latest
      memory_limit: 134217728     # 128MB
      cpu_limit: 0.25
      network_mode: bridge
      read_only: false
```

### Secrets Injection

Inject secrets securely into containers without exposing them in config files.

#### Secret References

Use the `${secret:path}` syntax to reference secrets in environment variables:

```yaml
servers:
  - id: github-isolated
    runtime:
      type: container
      image: "ghcr.io/modelcontextprotocol/server-github:latest"

    # Reference secrets using ${secret:path} syntax
    env:
      GITHUB_TOKEN: "${secret:github/token}"
      API_KEY: "${secret:api/key}"
      DB_PASSWORD: "${secret:database/password}"
```

Secrets are resolved at server registration time based on the configured provider.

#### Secret Providers

```yaml
secrets:
  enabled: true
  encryption_key_env: "COLLOID_ENCRYPTION_KEY"

  # Provider type: memory, file, env, vault
  provider: "env"  # Recommended for Kubernetes

  # File provider settings
  # file_path: "secrets.json"

  # Vault provider settings
  # vault_addr: "https://vault.example.com"
  # vault_token: "hvs.xxx"  # Or use VAULT_TOKEN env var
  # vault_mount: "secret"
```

**Available Providers:**
- **env**: Environment variables with `COLLOID_SECRET_` prefix (ideal for Kubernetes)
- **file**: JSON file with encrypted values
- **vault**: HashiCorp Vault KV v2 secrets engine
- **memory**: In-memory (development only)

#### How It Works

```
┌─────────────────────────────────────────────────────────────────────┐
│                    Secret Injection Flow                             │
│                                                                      │
│  1. Config references secret:                                        │
│     env:                                                             │
│       GITHUB_TOKEN: "${secret:github/token}"                        │
│                                                                      │
│  2. Colloid resolves secret at server registration:                 │
│     ┌─────────────┐                                                 │
│     │   Colloid   │──── GET secret ────────────>│ Provider │        │
│     │             │<─── "ghp_xxx..." ───────────│ (env/file/vault)  │
│     └─────────────┘                                                 │
│                                                                      │
│  3. Secret injected as environment variable:                        │
│     docker run -e GITHUB_TOKEN=ghp_xxx... image                     │
│                                                                      │
│  4. Secret NEVER stored in:                                         │
│     ❌ Config files                                                  │
│     ❌ Container labels                                              │
│     ❌ Logs                                                          │
│     ❌ Process arguments                                             │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

#### Kubernetes Secrets

```yaml
servers:
  - id: github
    runtime:
      type: container
      image: "ghcr.io/modelcontextprotocol/server-github:latest"
    
    # Mount Kubernetes secrets
    volumes:
      - type: secret
        name: github-credentials
        mount_path: /secrets
    
    env:
      GITHUB_TOKEN_FILE: "/secrets/token"
```

### Security Options Explained

#### Network Modes

| Mode | Description | Use Case |
|------|-------------|----------|
| `none` | No network access | Maximum isolation |
| `bridge` | Docker bridge network | Need external API access |
| `host` | Host network (not recommended) | Legacy compatibility |

```yaml
# No network - most secure
security:
  network_mode: none

# Bridge with specific access (future feature)
security:
  network_mode: bridge
  allowed_hosts:
    - "api.github.com"
    - "api.slack.com"
```

#### Linux Capabilities

```yaml
# Drop all capabilities (recommended)
security:
  cap_drop: ["ALL"]

# Add specific capability if needed
security:
  cap_drop: ["ALL"]
  cap_add: ["NET_BIND_SERVICE"]  # Only if binding to port < 1024
```

#### Resource Limits

```yaml
resources:
  memory: "256Mi"      # Hard memory limit
  memory_swap: "256Mi" # Disable swap
  cpu: "0.5"           # 50% of one CPU core
  pids_limit: 100      # Max 100 processes
```

### Rust Implementation

The container runtime uses `bollard` crate for Docker API and implements a custom `ContainerTransport` for stdio communication.

```rust
// crates/colloid-server/src/runtime/container.rs

/// Spawn a new MCP server in a container.
pub async fn spawn(
    &self,
    server_id: &str,
    config: &ContainerConfig,
) -> Result<(String, Box<dyn Transport>)> {
    // Create and start the container
    let container_id = self.start(server_id, config).await?;

    // Attach to container for stdio communication
    let transport = ContainerTransport::new(
        self.docker.clone(),
        container_id.clone()
    ).await?;

    Ok((container_id, Box::new(transport)))
}

/// ContainerTransport uses bollard's attach API for stdio communication.
pub struct ContainerTransport {
    docker: Docker,
    container_id: String,
    stdin: Arc<Mutex<AttachInput>>,   // AsyncWrite
    stdout: Arc<Mutex<AttachOutput>>, // Stream<LogOutput>
    line_buffer: Arc<Mutex<String>>,
    connected: AtomicBool,
}

#[async_trait]
impl Transport for ContainerTransport {
    async fn send(&self, request: &JsonRpcRequest) -> Result<()> {
        let json = serde_json::to_string(request)?;
        let data = format!("{}\n", json);

        let mut stdin = self.stdin.lock().await;
        stdin.write_all(data.as_bytes()).await?;
        stdin.flush().await?;
        Ok(())
    }

    async fn receive(&self) -> Result<JsonRpcResponse> {
        // Read from stdout stream, buffer lines, parse JSON
        // ...
    }
}
```

### Container Lifecycle

```
┌─────────────────────────────────────────────────────────────────────┐
│                    Container Lifecycle                               │
│                                                                      │
│  1. ServerRegistry::register_container(id, config)                  │
│     │                                                                │
│     ├──> ContainerRuntime::spawn(id, config)                        │
│     │    │                                                          │
│     │    ├──> docker.create_container(...)                          │
│     │    ├──> docker.start_container(id)                            │
│     │    └──> ContainerTransport::new(docker, id)                   │
│     │         │                                                     │
│     │         └──> docker.attach_container(stdin=true, stdout=true) │
│     │                                                                │
│     └──> Send initialize request via ContainerTransport             │
│                                                                      │
│  2. MCP Communication via ContainerTransport                        │
│     │                                                                │
│     ├──> send(): stdin.write_all(json + newline)                    │
│     └──> receive(): stdout.read_line() -> parse JSON                │
│                                                                      │
│  3. ServerRegistry::remove(id)                                       │
│     │                                                                │
│     └──> ContainerRuntime::stop(container_id)                       │
│          │                                                          │
│          ├──> docker.stop_container(id, timeout=10s)                │
│          └──> docker.remove_container(id, force=true)               │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

### Available Container Images

| Server | Image |
|--------|-------|
| GitHub | `ghcr.io/modelcontextprotocol/server-github` |
| Filesystem | `ghcr.io/modelcontextprotocol/server-filesystem` |
| Slack | `ghcr.io/modelcontextprotocol/server-slack` |
| PostgreSQL | `ghcr.io/modelcontextprotocol/server-postgres` |

### Characteristics

| Aspect | Description |
|--------|-------------|
| Startup | Medium (~1-2s) |
| Isolation | High - full container isolation |
| Network | Configurable (none/bridge/host) |
| Filesystem | Read-only by default |
| Resources | Configurable limits |
| Dependencies | Requires Docker daemon |

### When to Use

- ✅ Production environments
- ✅ Untrusted third-party MCP servers
- ✅ Multi-tenant deployments
- ✅ Compliance requirements (SOC2, HIPAA)
- ❌ Development (slower iteration)
- ❌ Environments without Docker

---

## Remote Runtime

Proxies requests to external MCP servers over HTTP/SSE.

### How It Works

```
┌─────────────────────────────────────────────────────────────────────┐
│                        Colloid Gateway                               │
│                                                                      │
│  ┌────────────────────────────────────────────────────────────────┐ │
│  │                    RemoteRuntime                                │ │
│  │                                                                 │ │
│  │   reqwest::Client                                               │ │
│  │   POST https://mcp.example.com/mcp                              │ │
│  │   Headers: Authorization, Content-Type                          │ │
│  └────────────────────────────────────────────────────────────────┘ │
└───────────────────────────────────┬─────────────────────────────────┘
                                    │ HTTPS
                                    ▼
┌─────────────────────────────────────────────────────────────────────┐
│                    External MCP Server                               │
│                    https://mcp.example.com                          │
│                                                                      │
│   POST /mcp     → JSON-RPC requests                                 │
│   GET  /mcp/sse → Server-Sent Events                                │
└─────────────────────────────────────────────────────────────────────┘
```

### Configuration

```yaml
servers:
  - id: external-api
    runtime:
      type: remote
      url: "https://mcp.example.com"
      headers:
        Authorization: "Bearer token123"
        X-Custom-Header: "value"
      timeout: 30s
      retry:
        max_attempts: 3
        initial_delay: 100ms
```

### SSRF Protection

Remote runtime includes built-in protection against Server-Side Request Forgery:

```rust
// Blocked addresses
❌ 127.0.0.0/8      (localhost)
❌ 10.0.0.0/8       (private)
❌ 172.16.0.0/12    (private)
❌ 192.168.0.0/16   (private)
❌ 169.254.169.254  (cloud metadata)
❌ 0.0.0.0/8        (unspecified)

// Allowed schemes
✅ https://
✅ http:// (with warning)
❌ file://
❌ ftp://
```

### Rust Implementation

```rust
// crates/colloid-server/src/runtime/remote.rs

impl RemoteRuntime {
    pub fn new(config: RemoteConfig) -> Result<Self> {
        // Validate URL for SSRF
        Self::validate_url(&config.url)?;
        
        let client = reqwest::Client::builder()
            .timeout(config.timeout)
            .build()?;
            
        Ok(Self { client, config })
    }
    
    fn validate_url(url: &str) -> Result<()> {
        let parsed = Url::parse(url)?;
        
        // Check scheme
        if !["http", "https"].contains(&parsed.scheme()) {
            return Err(ServerError::InvalidUrl("Only http/https allowed"));
        }
        
        // Check for private IPs
        if let Some(host) = parsed.host() {
            if is_private_ip(host) {
                return Err(ServerError::SsrfBlocked(host.to_string()));
            }
        }
        
        Ok(())
    }
}
```

### Characteristics

| Aspect | Description |
|--------|-------------|
| Startup | None (already running) |
| Isolation | N/A (external server) |
| Network | Outbound HTTPS only |
| Filesystem | N/A |
| Resources | N/A |
| Dependencies | Network connectivity |

### When to Use

- ✅ Third-party hosted MCP servers
- ✅ Microservices architecture
- ✅ Servers in different networks/clouds
- ❌ Local development
- ❌ Air-gapped environments

---

## Runtime Comparison

### Security Comparison

| Feature | Process | Container | Remote |
|---------|---------|-----------|--------|
| Network isolation | ❌ | ✅ | N/A |
| Filesystem isolation | ❌ | ✅ | N/A |
| Resource limits | ❌ | ✅ | N/A |
| Capability dropping | ❌ | ✅ | N/A |
| Seccomp filtering | ❌ | ✅ | N/A |
| SSRF protection | N/A | N/A | ✅ |

### Performance Comparison

| Metric | Process | Container | Remote |
|--------|---------|-----------|--------|
| Cold start | ~2s | ~2s | 0 |
| Warm start | ~100ms | ~500ms | 0 |
| Request latency | ~1ms | ~5ms | ~50-200ms |
| Memory overhead | Low | Medium | None |

### Decision Matrix

| Scenario | Recommended Runtime |
|----------|---------------------|
| Development | Process |
| Trusted internal servers | Process |
| Untrusted third-party | Container |
| Multi-tenant SaaS | Container |
| External API integration | Remote |
| Air-gapped environment | Process or Container |
| Maximum security | Container (network: none) |

---

## Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                        Colloid Gateway                               │
│                                                                      │
│  ┌───────────────────────────────────────────────────────────────┐  │
│  │                     ServerRegistry                             │  │
│  │                                                                │  │
│  │   servers: DashMap<ServerId, Arc<ServerInstance>>             │  │
│  │                                                                │  │
│  │   register() → spawn runtime → initialize MCP → store         │  │
│  │   get()      → lookup server instance                         │  │
│  │   list()     → list all server IDs                            │  │
│  └───────────────────────────────────────────────────────────────┘  │
│                              │                                       │
│              ┌───────────────┼───────────────┐                      │
│              ▼               ▼               ▼                      │
│  ┌───────────────┐  ┌───────────────┐  ┌───────────────┐           │
│  │ ProcessRuntime│  │ContainerRuntime│ │ RemoteRuntime │           │
│  │               │  │               │  │               │           │
│  │ spawn()       │  │ start()       │  │ connect()     │           │
│  │ → Command     │  │ → Docker API  │  │ → HTTP Client │           │
│  │ → StdioTransport│ │ → AttachTransport│ │ → RemoteTransport│     │
│  └───────┬───────┘  └───────┬───────┘  └───────┬───────┘           │
│          │                  │                  │                    │
└──────────┼──────────────────┼──────────────────┼────────────────────┘
           │                  │                  │
           ▼                  ▼                  ▼
    ┌────────────┐    ┌────────────┐    ┌────────────┐
    │   Local    │    │   Docker   │    │  External  │
    │  Process   │    │ Container  │    │   Server   │
    │  (stdio)   │    │  (attach)  │    │   (HTTP)   │
    └────────────┘    └────────────┘    └────────────┘
```

---

## See Also

- [Configuration Guide](CONFIGURATION.md) - Full configuration reference
- [Security Guide](SECURITY.md) - Security features and best practices
- [Deployment Guide](DEPLOYMENT.md) - Production deployment options
- [Container Runtime Skill](../.claude/skills/container-runtime.md) - Implementation details
