# Rust Patterns Skill

Expert knowledge for Rust development patterns in the Colloid project.

> Related: [CLAUDE.md](../../CLAUDE.md#code-patterns) | [INDEX.md](../../INDEX.md)

## Project Crate Structure

```
colloid/
├── crates/
│   ├── colloid/              # Main binary
│   ├── colloid-core/         # Protocol, transport, session, router
│   ├── colloid-server/       # Registry, runtime, health
│   └── colloid-admin/        # Auth, RBAC, audit, metrics
```

## Async Patterns

### Tokio Runtime
```rust
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .json()
        .init();

    // Load config
    let config = Config::load()?;

    // Create and run gateway
    let gateway = Gateway::new(config).await?;
    gateway.run_until_shutdown().await
}
```

### Async Traits
```rust
use async_trait::async_trait;

#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, message: &JsonRpcMessage) -> Result<()>;
    async fn receive(&self) -> Result<JsonRpcMessage>;
    async fn close(&self) -> Result<()>;
    fn is_connected(&self) -> bool;
}

#[async_trait]
impl Transport for StdioTransport {
    async fn send(&self, message: &JsonRpcMessage) -> Result<()> {
        let json = serde_json::to_string(message)?;
        self.stdin.lock().await.write_all(json.as_bytes()).await?;
        self.stdin.lock().await.write_all(b"\n").await?;
        Ok(())
    }

    async fn receive(&self) -> Result<JsonRpcMessage> {
        let mut line = String::new();
        self.stdout.lock().await.read_line(&mut line).await?;
        Ok(serde_json::from_str(&line)?)
    }

    async fn close(&self) -> Result<()> {
        // Signal process to exit
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}
```

### Graceful Shutdown
```rust
use tokio::signal;
use tokio::sync::watch;

pub struct Gateway {
    shutdown_tx: watch::Sender<bool>,
    shutdown_rx: watch::Receiver<bool>,
}

impl Gateway {
    pub async fn run_until_shutdown(&self) -> Result<()> {
        let shutdown_signal = async {
            let ctrl_c = signal::ctrl_c();
            let mut sigterm = signal::unix::signal(signal::unix::SignalKind::terminate())?;

            tokio::select! {
                _ = ctrl_c => {},
                _ = sigterm.recv() => {},
            }
            Ok::<_, std::io::Error>(())
        };

        tokio::select! {
            result = self.run() => result,
            _ = shutdown_signal => {
                tracing::info!("Shutdown signal received");
                self.shutdown_tx.send(true)?;
                self.graceful_shutdown().await
            }
        }
    }

    async fn graceful_shutdown(&self) -> Result<()> {
        tracing::info!("Starting graceful shutdown");
        // Close sessions, stop servers, flush audit logs
        Ok(())
    }
}
```

## Error Handling

### Per-Crate Error Types
```rust
// colloid-core/src/error.rs
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("Transport error: {0}")]
    Transport(#[from] std::io::Error),

    #[error("JSON-RPC error: code={code}, message={message}")]
    JsonRpc { code: i32, message: String },

    #[error("Session not found: {0}")]
    SessionNotFound(String),

    #[error("Server not found: {0}")]
    ServerNotFound(String),

    #[error("Invalid tool name: {0}")]
    InvalidToolName(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, CoreError>;
```

```rust
// colloid-admin/src/error.rs
#[derive(Debug, Error)]
pub enum AdminError {
    #[error("Authentication failed: {0}")]
    AuthFailed(String),

    #[error("Authorization denied: {0}")]
    AuthzDenied(String),

    #[error("Rate limit exceeded")]
    RateLimited,

    #[error("OIDC error: {0}")]
    Oidc(String),

    #[error("JWT error: {0}")]
    Jwt(#[from] jsonwebtoken::errors::Error),
}
```

### Error Conversion
```rust
// In main binary, convert to anyhow for convenience
use anyhow::{Context, Result};

async fn handle_request(req: Request) -> Result<Response> {
    let session = session_manager
        .get(&req.session_id)
        .await
        .context("Failed to get session")?;

    let result = router
        .route(&session, &req)
        .await
        .context("Failed to route request")?;

    Ok(result)
}
```

## Session Management Pattern

```rust
use dashmap::DashMap;
use std::sync::Arc;

pub struct SessionManager {
    sessions: DashMap<SessionId, Arc<Session>>,
    config: SessionConfig,
}

pub struct Session {
    pub id: SessionId,
    pub identity: Identity,
    pub client_info: ClientInfo,
    pub server_sessions: DashMap<ServerId, ServerSession>,
    pub created_at: DateTime<Utc>,
    pub last_activity: RwLock<DateTime<Utc>>,
}

impl SessionManager {
    pub async fn create(&self, identity: Identity, client_info: ClientInfo) -> Result<Arc<Session>> {
        // Check max sessions per user
        let user_sessions = self.sessions
            .iter()
            .filter(|s| s.identity.subject == identity.subject)
            .count();

        if user_sessions >= self.config.max_per_user {
            return Err(CoreError::TooManySessions);
        }

        let session = Arc::new(Session {
            id: SessionId::new(),
            identity,
            client_info,
            server_sessions: DashMap::new(),
            created_at: Utc::now(),
            last_activity: RwLock::new(Utc::now()),
        });

        self.sessions.insert(session.id.clone(), session.clone());
        Ok(session)
    }

    pub async fn get(&self, id: &SessionId) -> Option<Arc<Session>> {
        self.sessions.get(id).map(|s| s.clone())
    }

    pub async fn touch(&self, id: &SessionId) {
        if let Some(session) = self.sessions.get(id) {
            *session.last_activity.write().await = Utc::now();
        }
    }

    pub async fn cleanup_expired(&self) {
        let now = Utc::now();
        let timeout = self.config.timeout;

        self.sessions.retain(|_, session| {
            let last = *session.last_activity.read().blocking_read();
            now - last < timeout
        });
    }
}
```

## Tool Router Pattern

```rust
pub struct ToolRouter {
    /// Map of server_id -> server tools
    server_tools: DashMap<ServerId, Vec<Tool>>,
}

impl ToolRouter {
    /// Parse namespaced tool name: "github:create_issue" -> ("github", "create_issue")
    pub fn parse_tool_name(&self, namespaced: &str) -> Result<(ServerId, String)> {
        let (server_id, tool_name) = namespaced
            .split_once(':')
            .ok_or_else(|| CoreError::InvalidToolName(namespaced.to_string()))?;

        Ok((ServerId::from(server_id), tool_name.to_string()))
    }

    /// Aggregate tools from all servers with namespacing
    pub async fn aggregate_tools(&self, session: &Session) -> Vec<Tool> {
        let mut all_tools = Vec::new();

        for entry in session.server_sessions.iter() {
            let server_id = entry.key();
            if let Some(tools) = self.server_tools.get(server_id) {
                for tool in tools.iter() {
                    all_tools.push(Tool {
                        name: format!("{}:{}", server_id, tool.name),
                        description: tool.description.clone(),
                        input_schema: tool.input_schema.clone(),
                    });
                }
            }
        }

        all_tools
    }

    /// Route tool call to correct server
    pub async fn route_call(
        &self,
        session: &Session,
        namespaced_name: &str,
        arguments: Value,
    ) -> Result<ToolResult> {
        let (server_id, tool_name) = self.parse_tool_name(namespaced_name)?;

        let server_session = session
            .server_sessions
            .get(&server_id)
            .ok_or_else(|| CoreError::ServerNotFound(server_id.to_string()))?;

        server_session.call_tool(&tool_name, arguments).await
    }
}
```

## Builder Pattern

```rust
#[derive(Default)]
pub struct GatewayBuilder {
    config: Option<GatewayConfig>,
    session_manager: Option<Arc<SessionManager>>,
    server_registry: Option<Arc<ServerRegistry>>,
    auth_provider: Option<Arc<dyn AuthProvider>>,
}

impl GatewayBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn config(mut self, config: GatewayConfig) -> Self {
        self.config = Some(config);
        self
    }

    pub fn session_manager(mut self, sm: Arc<SessionManager>) -> Self {
        self.session_manager = Some(sm);
        self
    }

    pub fn server_registry(mut self, registry: Arc<ServerRegistry>) -> Self {
        self.server_registry = Some(registry);
        self
    }

    pub fn auth_provider(mut self, provider: Arc<dyn AuthProvider>) -> Self {
        self.auth_provider = Some(provider);
        self
    }

    pub fn build(self) -> Result<Gateway> {
        let config = self.config.ok_or(CoreError::MissingConfig("config"))?;

        Ok(Gateway {
            config,
            session_manager: self.session_manager.unwrap_or_else(|| {
                Arc::new(SessionManager::new(SessionConfig::default()))
            }),
            server_registry: self.server_registry.ok_or(CoreError::MissingConfig("registry"))?,
            auth_provider: self.auth_provider.ok_or(CoreError::MissingConfig("auth"))?,
        })
    }
}
```

## Channel Patterns

```rust
use tokio::sync::{mpsc, oneshot};

// Request-response pattern
pub struct McpRequest {
    pub message: JsonRpcRequest,
    pub response_tx: oneshot::Sender<Result<JsonRpcResponse>>,
}

// Worker pool pattern
pub struct ServerConnectionPool {
    request_tx: mpsc::Sender<McpRequest>,
}

impl ServerConnectionPool {
    pub fn new(transport: Box<dyn Transport>, pool_size: usize) -> Self {
        let (tx, rx) = mpsc::channel(100);

        // Spawn worker
        tokio::spawn(Self::worker(rx, transport));

        Self { request_tx: tx }
    }

    async fn worker(
        mut rx: mpsc::Receiver<McpRequest>,
        transport: Box<dyn Transport>,
    ) {
        while let Some(req) = rx.recv().await {
            let result = transport.send(&req.message.into()).await
                .and_then(|_| transport.receive().await)
                .and_then(|msg| msg.try_into());

            let _ = req.response_tx.send(result);
        }
    }

    pub async fn call(&self, request: JsonRpcRequest) -> Result<JsonRpcResponse> {
        let (tx, rx) = oneshot::channel();

        self.request_tx.send(McpRequest {
            message: request,
            response_tx: tx,
        }).await?;

        rx.await?
    }
}
```

## Testing Patterns

### Unit Test with Mock
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use mockall::mock;

    mock! {
        pub Transport {}

        #[async_trait]
        impl Transport for Transport {
            async fn send(&self, message: &JsonRpcMessage) -> Result<()>;
            async fn receive(&self) -> Result<JsonRpcMessage>;
            async fn close(&self) -> Result<()>;
            fn is_connected(&self) -> bool;
        }
    }

    #[tokio::test]
    async fn test_tool_routing() {
        let router = ToolRouter::new();

        // Test namespaced parsing
        let (server_id, tool) = router.parse_tool_name("github:create_issue").unwrap();
        assert_eq!(server_id.as_str(), "github");
        assert_eq!(tool, "create_issue");

        // Test invalid format
        let result = router.parse_tool_name("invalid");
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_session_lifecycle() {
        let manager = SessionManager::new(SessionConfig {
            timeout: Duration::from_secs(60),
            max_per_user: 5,
        });

        let identity = Identity {
            subject: "user123".to_string(),
            roles: vec!["developer".to_string()],
            ..Default::default()
        };

        let session = manager.create(identity, ClientInfo::default()).await.unwrap();
        assert!(manager.get(&session.id).await.is_some());
    }
}
```

### Integration Test
```rust
// tests/e2e/gateway_test.rs
use mcp_gateway_core::*;

#[tokio::test]
async fn test_full_mcp_flow() {
    // Start test gateway
    let gateway = TestGateway::start().await;

    // Initialize
    let init_response = gateway.request(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "test", "version": "1.0.0"}
        }
    })).await.unwrap();

    assert!(init_response["result"]["capabilities"].is_object());

    // List tools
    let tools_response = gateway.request(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list"
    })).await.unwrap();

    assert!(tools_response["result"]["tools"].is_array());
}
```

## Performance Tips

```rust
// Use Arc for shared immutable data
let config = Arc::new(config);

// Use DashMap for concurrent access
let sessions: DashMap<SessionId, Session> = DashMap::new();

// Use RwLock only when needed
let last_activity: RwLock<DateTime<Utc>> = RwLock::new(Utc::now());

// Prefer channels over mutexes for communication
let (tx, rx) = mpsc::channel(100);

// Use connection pooling
let pool = ConnectionPool::new(max_connections);

// Cache frequently accessed data
let capabilities_cache: Cache<ServerId, ServerCapabilities> = Cache::new(100);
```
