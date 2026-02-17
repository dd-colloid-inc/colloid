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

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("Workflow error: {0}")]
    WorkflowError(String),

    #[error("Request timeout after {0:?}")]
    Timeout(Duration),

    #[error("Circuit breaker open: {0}")]
    CircuitOpen(String),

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

/// Transport trait with atomic request/response.
#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, request: &JsonRpcRequest) -> Result<()>;
    async fn receive(&self) -> Result<JsonRpcResponse>;
    async fn close(&self) -> Result<()>;
    fn is_connected(&self) -> bool;

    /// Atomic send+receive. Override for transports needing
    /// a lock across both operations (e.g., shared connections).
    async fn request(&self, request: &JsonRpcRequest) -> Result<JsonRpcResponse> {
        self.send(request).await?;
        self.receive().await
    }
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

### DashMap with Per-Entry Mutex

For values that need atomic read-modify-write (e.g., token buckets), use `DashMap<K, Mutex<V>>`:

```rust
use dashmap::DashMap;
use std::sync::Mutex;

pub struct RateLimiter {
    buckets: DashMap<String, Mutex<TokenBucket>>,
}

impl RateLimiter {
    pub fn check(&self, key: &str) -> bool {
        let entry = self.buckets
            .entry(key.to_string())
            .or_insert_with(|| Mutex::new(TokenBucket::new()));
        let mut bucket = entry.lock().unwrap_or_else(|p| p.into_inner());
        bucket.try_consume()
    }
}
```

### RwLock Poison Recovery

Never panic on poisoned locks — recover with `unwrap_or_else`:

```rust
// WRONG: panics if another thread panicked while holding the lock
let data = self.secrets.read().unwrap();

// CORRECT: recovers from poisoned lock
let data = self.secrets.read().unwrap_or_else(|p| p.into_inner());
let mut data = self.secrets.write().unwrap_or_else(|p| p.into_inner());
```

### Atomic Counters for Unique IDs

Use `AtomicI64` for generating unique request IDs across threads:

```rust
use std::sync::atomic::{AtomicI64, Ordering};

static NEXT_REQUEST_ID: AtomicI64 = AtomicI64::new(1);

let request = JsonRpcRequest::new(
    NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed),
    "tools/call",
);
```

### Bounded VecDeque Buffer

Use `VecDeque` with a capacity limit to prevent unbounded memory growth:

```rust
use std::collections::VecDeque;

const MAX_BUFFER_SIZE: usize = 10_000;

let mut buffer = VecDeque::with_capacity(MAX_BUFFER_SIZE);
if buffer.len() >= MAX_BUFFER_SIZE {
    buffer.pop_front(); // Drop oldest entry
}
buffer.push_back(new_event);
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
| Concurrent mutable values | `DashMap<K, Mutex<V>>` for per-key locking |
| Lock recovery | `.unwrap_or_else(\|p\| p.into_inner())` on RwLock/Mutex |
| Unique IDs | `AtomicI64` static counter with `Ordering::Relaxed` |
| Bounded buffers | `VecDeque` with capacity limit, drop oldest |
| Async traits | `#[async_trait]` |
| Async channels | `tokio::sync::mpsc` (never `std::sync::mpsc` in async code) |
| Atomic file writes | Write to `.tmp` then `fs::rename()` |
| Logging | `tracing` macros |
| Serialization | `serde` with `#[derive(Serialize, Deserialize)]` |

## Checklist

- [ ] Error type with `thiserror`
- [ ] `Result` type alias
- [ ] `#[instrument]` on async functions
- [ ] `Arc` for shared state
- [ ] `DashMap` for concurrent collections
- [ ] No `.unwrap()` on locks — use poison recovery
- [ ] No hardcoded JSON-RPC IDs — use `AtomicI64` counter
- [ ] Bounded buffers for any growable collection
- [ ] `tokio::sync::mpsc` for async channels (not `std::sync::mpsc`)
- [ ] Tests in `#[cfg(test)]` module
