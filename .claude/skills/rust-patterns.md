# Rust Patterns Skill

Rust idioms and patterns used in Colloid. Use when implementing new features or refactoring.

> Related: [CLAUDE.md](../../CLAUDE.md)

## Crate Structure

```
crates/
├── colloid/           # Binary: handlers, middleware, config
├── colloid-core/      # Library: protocol, session, router, inspection
├── colloid-server/    # Library: registry, runtime, secrets, resilience
├── colloid-admin/     # Library: auth, rbac, audit, telemetry
└── colloid-operator/  # Binary: Kubernetes operator
```

## Error Handling

Each crate defines its own error type:

```rust
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Session not found: {0}")]
    SessionNotFound(String),

    #[error("Server not found: {0}")]
    ServerNotFound(String),

    #[error("Transport error: {0}")]
    Transport(#[from] std::io::Error),
}
```

## Async Traits

```rust
use async_trait::async_trait;

#[async_trait]
pub trait Runtime: Send + Sync {
    async fn start(&self, config: &ServerConfig) -> Result<Box<dyn Transport>>;
    async fn stop(&self, server_id: &str) -> Result<()>;
}
```

## Shared State

Use `Arc` for shared ownership, `DashMap` for concurrent access:

```rust
pub struct SessionManager {
    sessions: DashMap<String, Arc<Session>>,
}

// In handler
async fn handler(State(state): State<Arc<AppState>>) -> Result<Response> {
    // state is Arc-cloned, cheap
}
```

## Configuration

Deserialize with `serde`, validate on load:

```rust
#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default = "default_port")]
    pub port: u16,
}

fn default_port() -> u16 { 3001 }

impl Config {
    pub fn load(path: &str) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = serde_yaml::from_str(&content)?;
        config.validate()?;
        Ok(config)
    }
}
```

## Builder Pattern

```rust
pub struct ServerConfig {
    pub id: String,
    pub command: String,
    pub args: Vec<String>,
}

impl ServerConfig {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            command: String::new(),
            args: Vec::new(),
        }
    }

    pub fn command(mut self, cmd: impl Into<String>) -> Self {
        self.command = cmd.into();
        self
    }
}
```

## Common Imports

```rust
use std::sync::Arc;
use dashmap::DashMap;
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use async_trait::async_trait;
use tracing::{info, warn, error, instrument};
```

## Conventions

| Convention | Pattern |
|------------|---------|
| Error types | `{Crate}Error` enum with `thiserror` |
| Result alias | `pub type Result<T> = std::result::Result<T, CrateError>` |
| Shared state | `Arc<T>` or `DashMap<K, V>` |
| Async traits | `#[async_trait]` |
| Logging | `tracing` macros |
| Serialization | `serde` with `#[derive(Serialize, Deserialize)]` |

## Checklist

- [ ] Error type with `thiserror`
- [ ] `Result` type alias
- [ ] `#[instrument]` on async functions
- [ ] `Arc` for shared state
- [ ] `DashMap` for concurrent collections
- [ ] Tests in `#[cfg(test)]` module
