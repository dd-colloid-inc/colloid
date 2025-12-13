# Container Runtime Skill

Docker container isolation for MCP servers. Use when implementing container-based server runtime.

> Related: [docs/RUNTIMES.md](../../docs/RUNTIMES.md) | [CLAUDE.md](../../CLAUDE.md)

## Quick Reference

| Component | Location | Purpose |
|-----------|----------|---------|
| Container runtime | `colloid-server/src/runtime/container.rs` | Docker management |
| Security config | `colloid-server/src/runtime/container.rs` | Isolation settings |
| Process runtime | `colloid-server/src/runtime/process.rs` | Local stdio |
| Remote runtime | `colloid-server/src/runtime/remote.rs` | HTTP proxy |

## Configuration

```yaml
servers:
  - id: isolated-server
    runtime:
      type: container
      image: "mcp-server:latest"

      security:
        network_mode: none      # none | bridge | host
        read_only: true         # Read-only filesystem
        cap_drop: [ALL]         # Drop all capabilities
        user: "1000:1000"       # Non-root user

      resources:
        memory: "256Mi"
        cpu: "0.5"
        pids_limit: 100

    env:
      API_KEY: "${API_KEY}"
```

## Security Levels

### Maximum Isolation (Untrusted)
```yaml
security:
  network_mode: none
  read_only: true
  cap_drop: [ALL]
  no_new_privileges: true
  seccomp_profile: strict
```

### Standard Isolation (Semi-trusted)
```yaml
security:
  network_mode: bridge
  read_only: true
  cap_drop: [ALL]
  cap_add: [NET_BIND_SERVICE]
```

### Minimal Isolation (Trusted)
```yaml
security:
  network_mode: bridge
  read_only: false
```

## Runtime Trait

```rust
#[async_trait]
pub trait Runtime: Send + Sync {
    async fn start(&self, config: &ServerConfig) -> Result<Box<dyn Transport>>;
    async fn stop(&self, server_id: &str) -> Result<()>;
    async fn health_check(&self, server_id: &str) -> Result<HealthStatus>;
}
```

## Container Lifecycle

```
register() → start() → health_check() → [tool calls] → stop()
     │          │            │
     │          │            └── Periodic checks
     │          └── Attach to stdio
     └── Validate config
```

## Secret Injection

```yaml
servers:
  - id: github
    env:
      # From environment
      GITHUB_TOKEN: "${GITHUB_TOKEN}"
      # From secrets store (if enabled)
      API_KEY: "${secret:api-keys/github}"
```

## Resource Limits

| Resource | Recommendation | Purpose |
|----------|---------------|---------|
| `memory` | 256Mi-1Gi | Prevent OOM |
| `cpu` | 0.5-2.0 | Fair scheduling |
| `pids_limit` | 100 | Prevent fork bombs |

## Checklist

- [ ] `network_mode: none` for untrusted servers
- [ ] `read_only: true` filesystem
- [ ] `cap_drop: [ALL]` capabilities
- [ ] Resource limits set
- [ ] Non-root user configured
- [ ] Health checks enabled
