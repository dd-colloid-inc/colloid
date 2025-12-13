# Add Runtime Command

Create a new runtime executor for Colloid.

## Instructions

Create a new runtime executor named: $ARGUMENTS

Follow these steps:

1. Create the runtime file at `crates/colloid-server/src/runtime/{name}.rs`

2. Implement the runtime structure:
```rust
use async_trait::async_trait;
use crate::runtime::{Runtime, ServerInstance, RuntimeConfig, HealthStatus};
use mcp_gateway_core::error::Result;

pub struct {Name}Runtime {
    // Runtime-specific fields
}

impl {Name}Runtime {
    pub async fn new(/* config params */) -> Result<Self> {
        Ok(Self {
            // Initialize fields
        })
    }
}

#[async_trait]
impl Runtime for {Name}Runtime {
    async fn spawn(&self, config: &RuntimeConfig) -> Result<ServerInstance> {
        // Spawn server instance
        todo!("Implement server spawning")
    }

    async fn stop(&self, instance: &ServerInstance) -> Result<()> {
        // Stop server instance
        todo!("Implement server stopping")
    }

    async fn restart(&self, instance: &ServerInstance) -> Result<()> {
        self.stop(instance).await?;
        // Re-spawn logic
        Ok(())
    }

    async fn health_check(&self, instance: &ServerInstance) -> Result<HealthStatus> {
        // Check instance health
        todo!("Implement health check")
    }

    fn runtime_type(&self) -> &str {
        "{name}"
    }
}
```

3. Add module to `crates/colloid-server/src/runtime/mod.rs`:
```rust
mod {name};
pub use {name}::{Name}Runtime;
```

4. Register in the runtime factory:
```rust
// crates/colloid-server/src/runtime/mod.rs

pub fn create_runtime(config: &RuntimeConfig) -> Result<Box<dyn Runtime>> {
    match config.runtime_type.as_str() {
        "process" => Ok(Box::new(ProcessRuntime::new()?)),
        "remote" => Ok(Box::new(RemoteRuntime::new(config)?)),
        "{name}" => Ok(Box::new({Name}Runtime::new()?)),
        _ => Err(ServerError::UnknownRuntime(config.runtime_type.clone())),
    }
}
```

5. Add configuration support in `ServerConfig`:
```rust
#[derive(Debug, Clone, Deserialize)]
pub struct {Name}RuntimeConfig {
    // Runtime-specific config fields
}
```

6. Create tests in the same file:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_{name}_runtime_lifecycle() {
        // Test spawn, health, stop
    }
}
```

7. Create integration tests in `tests/`:
```rust
#[tokio::test]
async fn test_{name}_runtime_integration() {
    // Test full lifecycle with actual server
}
```

8. Document any external dependencies or system requirements

## Existing Runtimes

- **ProcessRuntime**: Spawns MCP servers as local processes (stdio transport)
- **RemoteRuntime**: Connects to existing MCP servers (HTTP/SSE transport)
- **ContainerRuntime**: Docker container-based server execution with security isolation

## Future Runtimes

- **WasmRuntime**: WebAssembly sandbox execution (Phase 4+)

## Related Documentation

- [ARCHITECTURE.md](../../ARCHITECTURE.md) - Container isolation architecture
- [container-runtime.md](../skills/container-runtime.md) - Container runtime implementation guide

Report the files created and integration steps needed.
