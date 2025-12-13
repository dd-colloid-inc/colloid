# Colloid Development Guide

Development guide for Claude Code when working on Colloid (MCP Gateway).

> For architecture details, see [ARCHITECTURE.md](ARCHITECTURE.md).
> For usage and API, see [README.md](README.md).
> For documentation index, see [INDEX.md](INDEX.md).

---

## ⚠️ MANDATORY: Post-Task Checkpoints

**IMPORTANT**: After completing ANY code modification task, you MUST run these checkpoints in order:

```bash
# 1. Format check
cargo fmt --check

# 2. Linting
cargo clippy -- -D warnings

# 3. Unit tests
cargo test

# 4. Compilation check
cargo check
```

### Checkpoint Rules:
1. **Always run checkpoints** after modifying `.rs` files
2. **Fix all errors** before marking task complete
3. **Report results** to user with pass/fail status
4. If any checkpoint fails, fix the issue and re-run all checkpoints

### Quick Checkpoint Command:
```bash
cargo fmt && cargo clippy -- -D warnings && cargo test && cargo check
```

---

## Related Skills & Commands

This guide is complemented by specialized skills and commands:

| Skill | Purpose |
|-------|---------|
| [mcp-protocol.md](.claude/skills/mcp-protocol.md) | MCP protocol types, messages, routing |
| [security.md](.claude/skills/security.md) | Auth, RBAC, audit patterns |
| [observability.md](.claude/skills/observability.md) | OpenTelemetry, metrics, logging |
| [testing.md](.claude/skills/testing.md) | Unit, integration, E2E test patterns |
| [container-runtime.md](.claude/skills/container-runtime.md) | Docker isolation, security policies |
| [rust-patterns.md](.claude/skills/rust-patterns.md) | Rust idioms, async patterns |

| Command | Purpose |
|---------|---------|
| `/build` | Build project with various options |
| `/test` | Run tests with coverage |
| `/lint` | Check formatting and clippy |
| `/add-runtime` | Scaffold new runtime type |
| `/add-middleware` | Scaffold new HTTP middleware |
| `/review` | Code review checklist |

## Build & Run

```bash
# Build
cargo build
cargo build --release

# Run
cargo run -p colloid -- --config config/gateway.yaml

# Test
cargo test
cargo test -p colloid-core

# Lint
cargo fmt && cargo clippy -- -D warnings

# Docs
cargo doc --open

# Debug logging
RUST_LOG=colloid=debug cargo run
RUST_LOG=colloid_server::resilience=trace cargo run
```

## Project Structure

```
crates/
├── colloid/                  # Main binary
│   └── src/
│       ├── main.rs
│       ├── handlers/         # Request handlers
│       │   ├── mcp.rs        # MCP JSON-RPC handler
│       │   ├── config.rs     # Auto-config client endpoints
│       │   ├── health.rs     # Health/ready endpoints
│       │   ├── metrics.rs    # Prometheus metrics endpoint
│       │   ├── servers.rs    # Server management endpoints
│       │   ├── sse.rs        # SSE transport handler
│       │   ├── ui.rs         # Web UI handler
│       │   └── workflow.rs   # Workflow execution handler
│       ├── middleware/       # HTTP middleware
│       └── config.rs
├── colloid-core/             # Protocol & transport
│   └── src/
│       ├── protocol/         # JSON-RPC, MCP types
│       ├── filter/           # Request/response filtering
│       ├── workflow/         # Workflow engine
│       ├── router.rs         # Tool/resource routing
│       ├── session.rs        # Session management
│       ├── transport.rs      # Transport abstraction
│       ├── validation.rs     # Input validation
│       └── error.rs          # Error types
├── colloid-server/           # Server management
│   └── src/
│       ├── runtime/          # Process, container, remote
│       │   ├── process.rs    # Stdio process runtime
│       │   ├── container.rs  # Docker container runtime
│       │   ├── remote.rs     # HTTP proxy runtime
│       │   └── stdio.rs      # Stdio transport
│       ├── resilience/       # Resilience patterns
│       │   ├── circuit_breaker.rs  # Circuit breaker
│       │   ├── health.rs     # Health checking
│       │   ├── retry.rs      # Retry logic
│       │   └── timeout.rs    # Timeout handling
│       ├── secrets/          # Secret management
│       ├── registry.rs       # Server catalog
│       ├── pool.rs           # Connection pooling
│       └── error.rs          # Error types
├── colloid-admin/            # Enterprise features
│   └── src/
│       ├── auth/             # OAuth 2.1, JWT, API key
│       │   ├── oauth2.rs     # OAuth 2.1 with PKCE/DPoP
│       │   ├── jwt.rs        # JWT validation
│       │   └── api_key.rs    # API key auth
│       ├── rbac/             # Role-based access control
│       │   ├── engine.rs     # RBAC engine
│       │   └── rate_limit.rs # Rate limiting
│       ├── audit/            # Audit logging
│       ├── telemetry/        # OpenTelemetry
│       ├── idempotency/      # Idempotency handling
│       └── error.rs          # Error types
└── colloid-operator/         # Kubernetes operator (optional)
    └── src/
        ├── controller.rs     # Reconciliation logic
        ├── crd.rs            # Custom Resource Definitions
        └── error.rs          # Error types
```

---

## Code Patterns

### Error Handling

Each crate defines its own error type with thiserror:

```rust
// colloid-core/src/error.rs
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Session not found: {0}")]
    SessionNotFound(String),

    #[error("Server not found: {0}")]
    ServerNotFound(String),

    #[error("Invalid tool name: {0}")]
    InvalidToolName(String),

    #[error("Request timeout after {0:?}")]
    Timeout(Duration),

    #[error("Circuit breaker open: {0}")]
    CircuitOpen(String),

    #[error("Transport error: {0}")]
    Transport(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, CoreError>;
```

### Error to JSON-RPC Mapping

All errors must map to JSON-RPC error codes:

```rust
// colloid-core/src/protocol/error.rs

pub mod error_codes {
    pub const PARSE_ERROR: i32 = -32700;
    pub const INVALID_REQUEST: i32 = -32600;
    pub const METHOD_NOT_FOUND: i32 = -32601;
    pub const INVALID_PARAMS: i32 = -32602;
    pub const INTERNAL_ERROR: i32 = -32603;
    pub const SERVER_NOT_INITIALIZED: i32 = -32002;

    // Gateway-specific (-32100 to -32199)
    pub const SESSION_NOT_FOUND: i32 = -32100;
    pub const SERVER_NOT_FOUND: i32 = -32101;
    pub const TOOL_NOT_FOUND: i32 = -32102;
    pub const AUTHORIZATION_DENIED: i32 = -32103;
    pub const RATE_LIMITED: i32 = -32104;
    pub const TIMEOUT: i32 = -32105;
    pub const CIRCUIT_OPEN: i32 = -32106;
    pub const VALIDATION_ERROR: i32 = -32107;
}

impl From<CoreError> for JsonRpcError {
    fn from(e: CoreError) -> Self {
        match e {
            CoreError::SessionNotFound(id) => JsonRpcError {
                code: error_codes::SESSION_NOT_FOUND,
                message: format!("Session not found: {}", id),
                data: None,
            },
            CoreError::Timeout(d) => JsonRpcError {
                code: error_codes::TIMEOUT,
                message: format!("Request timeout after {:?}", d),
                data: None,
            },
            // ... other mappings
            _ => JsonRpcError {
                code: error_codes::INTERNAL_ERROR,
                message: e.to_string(),
                data: None,
            },
        }
    }
}
```

### Async Traits

```rust
use async_trait::async_trait;

#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, msg: &JsonRpcMessage) -> Result<()>;
    async fn receive(&self) -> Result<JsonRpcMessage>;
    async fn close(&self) -> Result<()>;
    fn is_connected(&self) -> bool;
}

#[async_trait]
pub trait Runtime: Send + Sync {
    async fn start(&self, config: &ServerConfig) -> Result<Box<dyn Transport>>;
    async fn stop(&self, server_id: &str) -> Result<()>;
    async fn health_check(&self, server_id: &str) -> Result<HealthStatus>;
}
```

### Session Management

```rust
use dashmap::DashMap;

pub struct SessionManager {
    sessions: DashMap<SessionId, Arc<Session>>,
    config: SessionConfig,
}

pub struct Session {
    pub id: SessionId,
    pub identity: Identity,
    pub server_sessions: DashMap<ServerId, ServerSession>,
    pub created_at: DateTime<Utc>,
    pub last_activity: RwLock<DateTime<Utc>>,
}
```

### Tool Router

```rust
impl ToolRouter {
    /// Parse "github:create_issue" -> ("github", "create_issue")
    pub fn parse_tool_name(&self, namespaced: &str) -> Result<(ServerId, String)> {
        let (server_id, tool_name) = namespaced
            .split_once(':')
            .ok_or_else(|| CoreError::InvalidToolName(namespaced.to_string()))?;
        Ok((ServerId::from(server_id), tool_name.to_string()))
    }
}
```

---

## Configuration Validation

Use `validator` crate for schema validation:

```rust
use validator::Validate;

#[derive(Debug, Deserialize, Validate)]
pub struct GatewayConfig {
    #[validate(nested)]
    pub server: ServerConfig,

    #[validate(nested)]
    pub auth: AuthConfig,

    #[validate(nested)]
    pub resilience: ResilienceConfig,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ServerConfig {
    #[validate(length(min = 1))]
    pub host: String,

    #[validate(range(min = 1, max = 65535))]
    pub port: u16,
}

#[derive(Debug, Deserialize, Validate)]
pub struct OidcConfig {
    #[validate(custom = "validate_https_url")]
    pub issuer: String,
}

fn validate_https_url(url: &str) -> Result<(), ValidationError> {
    let parsed = Url::parse(url).map_err(|_| ValidationError::new("invalid_url"))?;
    if parsed.scheme() != "https" {
        return Err(ValidationError::new("must_be_https"));
    }
    Ok(())
}
```

---

## Resilience Implementations

### Timeout

```rust
// colloid-server/src/resilience/timeout.rs

pub async fn with_timeout<T, F, E>(
    duration: Duration,
    operation: F,
) -> Result<T, CoreError>
where
    F: std::future::Future<Output = Result<T, E>>,
    E: Into<CoreError>,
{
    tokio::time::timeout(duration, operation)
        .await
        .map_err(|_| CoreError::Timeout(duration))?
        .map_err(Into::into)
}
```

### Circuit Breaker

```rust
// colloid-server/src/resilience/circuit_breaker.rs

pub struct CircuitBreaker {
    config: CircuitBreakerConfig,
    state: RwLock<CircuitState>,
    failure_count: AtomicU32,
    success_count: AtomicU32,
}

pub enum CircuitState {
    Closed,
    Open { since: Instant },
    HalfOpen,
}

impl CircuitBreaker {
    pub async fn call<T, F, E>(&self, operation: F) -> Result<T, CoreError>
    where
        F: std::future::Future<Output = Result<T, E>>,
        E: Into<CoreError>,
    {
        if !self.allow_request().await {
            return Err(CoreError::CircuitOpen("Circuit is open".into()));
        }

        match operation.await {
            Ok(result) => {
                self.record_success().await;
                Ok(result)
            }
            Err(e) => {
                self.record_failure().await;
                Err(e.into())
            }
        }
    }
}
```

### Retry

```rust
// colloid-server/src/resilience/retry.rs

pub async fn with_retry<T, F, Fut, E>(
    config: &RetryConfig,
    mut operation: F,
) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
{
    let mut delay = config.initial_delay;
    let mut attempt = 0;

    loop {
        attempt += 1;
        match operation().await {
            Ok(result) => return Ok(result),
            Err(e) if attempt >= config.max_attempts => return Err(e),
            Err(_) => {
                tokio::time::sleep(delay).await;
                delay = std::cmp::min(
                    Duration::from_secs_f64(delay.as_secs_f64() * config.multiplier),
                    config.max_delay,
                );
            }
        }
    }
}
```

---

## Input Validation

```rust
// colloid-core/src/protocol/validation.rs

use validator::Validate;
use lazy_static::lazy_static;
use regex::Regex;

lazy_static! {
    static ref TOOL_NAME_REGEX: Regex =
        Regex::new(r"^[a-zA-Z][a-zA-Z0-9_]*:[a-zA-Z][a-zA-Z0-9_]*$").unwrap();
}

#[derive(Debug, Deserialize, Validate)]
pub struct CallToolParams {
    #[validate(length(min = 3, max = 256))]
    #[validate(regex(path = "TOOL_NAME_REGEX"))]
    pub name: String,

    #[validate(custom = "validate_arguments")]
    pub arguments: Option<Value>,
}

fn validate_arguments(args: &Option<Value>) -> Result<(), ValidationError> {
    if let Some(value) = args {
        // Check depth (max 10)
        if json_depth(value) > 10 {
            return Err(ValidationError::new("too_deep"));
        }
        // Check size (max 1MB)
        if serde_json::to_string(value).map(|s| s.len()).unwrap_or(0) > 1_000_000 {
            return Err(ValidationError::new("too_large"));
        }
    }
    Ok(())
}
```

---

## Idempotency

```rust
// colloid-admin/src/idempotency/mod.rs

pub struct IdempotencyStore {
    cache: DashMap<String, CachedResult>,
    ttl: Duration,
}

impl IdempotencyStore {
    pub fn get(&self, key: &str) -> Option<JsonRpcResponse> {
        self.cache.get(key).and_then(|entry| {
            if entry.created_at.elapsed() < self.ttl {
                Some(entry.response.clone())
            } else {
                None
            }
        })
    }

    pub fn set(&self, key: String, response: JsonRpcResponse) {
        self.cache.insert(key, CachedResult {
            response,
            created_at: Instant::now(),
        });
    }
}
```

---

## API Versioning

```rust
// colloid/src/server.rs

pub fn create_router(state: AppState) -> Router {
    Router::new()
        .nest("/v1", v1_routes())
        .nest("/v2", v2_routes())
        .route("/mcp", post(v1::mcp_handler))  // Default
        .route("/health", get(health_handler))
        .route("/metrics", get(metrics_handler))
        .with_state(state)
}
```

---

## Common Tasks

### Adding a New MCP Method Handler

1. Add types to `colloid-core/src/protocol/messages.rs`
2. Add validation to `colloid-core/src/protocol/validation.rs`
3. Add routing in `colloid-core/src/router/`
4. Add handler in `colloid/src/handlers/mcp.rs`
5. Add error mapping if needed
6. Write tests

### Adding a New Runtime Type

1. Implement `Runtime` trait in `colloid-server/src/runtime/`
2. Add circuit breaker integration
3. Add to runtime factory
4. Update config parsing
5. Write integration tests

### Adding a New Auth Provider

1. Implement in `colloid-admin/src/auth/`
2. Add to auth middleware
3. Update config and validation
4. Write tests

---

## Testing

```rust
#[tokio::test]
async fn test_tool_routing() {
    let router = ToolRouter::new();
    let (server_id, tool_name) = router.parse_tool_name("github:create_issue").unwrap();
    assert_eq!(server_id.as_str(), "github");
    assert_eq!(tool_name, "create_issue");
}

#[tokio::test]
async fn test_circuit_breaker() {
    let cb = CircuitBreaker::new(CircuitBreakerConfig {
        failure_threshold: 2,
        recovery_timeout: Duration::from_millis(100),
        success_threshold: 1,
    });

    assert!(cb.allow_request().await);
    cb.record_failure().await;
    cb.record_failure().await;
    assert!(!cb.allow_request().await);  // Open

    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(cb.allow_request().await);  // Half-open
}
```

---

## Security Guidelines

- Validate all JSON-RPC input with size/depth limits
- Never log tokens, secrets, or API keys
- Use TLS for all connections
- Apply RBAC before routing
- Use constant-time comparison for secrets
- Validate file paths to prevent traversal

## Performance Tips

- Use `Arc` for shared state
- Use `DashMap` for concurrent access
- Connection pooling for remote servers
- Cache server capabilities
- Batch audit log writes
- Use circuit breakers to fail fast

---

## Container Runtime

```rust
// colloid-server/src/runtime/container.rs

use bollard::{
    container::{Config, CreateContainerOptions, StartContainerOptions},
    Docker,
};

pub struct ContainerRuntime {
    docker: Docker,
}

#[derive(Debug, Clone)]
pub struct ContainerConfig {
    pub image: String,
    pub security: ContainerSecurity,
    pub resources: ContainerResources,
    pub env_from_secrets: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ContainerSecurity {
    pub network_mode: NetworkMode,
    pub read_only: bool,
    pub cap_drop: Vec<String>,
    pub seccomp_profile: Option<String>,
    pub user: Option<String>,
}

#[derive(Debug, Clone)]
pub enum NetworkMode {
    None,
    Host,
    Bridge,
    Custom(String),
}

impl ContainerRuntime {
    pub async fn start_server(
        &self,
        server_id: &str,
        config: &ContainerConfig,
        secrets: &SecretStore,
    ) -> Result<Box<dyn Transport>> {
        // Resolve secrets to environment variables
        let mut env = Vec::new();
        for secret_ref in &config.env_from_secrets {
            let (key, secret_path) = parse_secret_ref(secret_ref)?;
            let value = secrets.get(secret_path).await?;
            env.push(format!("{}={}", key, value));
        }

        let container_config = Config {
            image: Some(config.image.clone()),
            env: Some(env),
            host_config: Some(bollard::models::HostConfig {
                network_mode: Some(config.security.network_mode.to_string()),
                read_only_rootfs: Some(config.security.read_only),
                cap_drop: Some(config.security.cap_drop.clone()),
                memory: config.resources.memory_bytes,
                nano_cpus: config.resources.cpu_nano,
                security_opt: config.security.seccomp_profile
                    .as_ref()
                    .map(|p| vec![format!("seccomp={}", p)]),
                ..Default::default()
            }),
            ..Default::default()
        };

        let container = self.docker
            .create_container(
                Some(CreateContainerOptions { name: server_id, .. }),
                container_config,
            )
            .await?;

        self.docker
            .start_container(&container.id, None::<StartContainerOptions<String>>)
            .await?;

        // Attach to container stdio
        Ok(Box::new(ContainerTransport::new(
            self.docker.clone(),
            container.id,
        )))
    }
}
```

---

## Request Filtering

```rust
// colloid-core/src/filter/mod.rs

#[async_trait]
pub trait RequestFilter: Send + Sync {
    async fn filter_request(&self, ctx: &FilterContext, request: &mut JsonRpcRequest)
        -> Result<FilterAction>;
}

#[async_trait]
pub trait ResponseFilter: Send + Sync {
    async fn filter_response(&self, ctx: &FilterContext, response: &mut JsonRpcResponse)
        -> Result<()>;
}

pub enum FilterAction {
    Continue,
    Block(JsonRpcError),
    Modify,
}

pub struct FilterContext {
    pub identity: Identity,
    pub session_id: String,
    pub server_id: Option<String>,
}

// Policy filter - block requests based on rules
pub struct PolicyFilter {
    rules: Vec<PolicyRule>,
}

#[derive(Debug, Clone)]
pub struct PolicyRule {
    pub action: PolicyAction,
    pub tool_pattern: Option<String>,
    pub unless_role: Option<String>,
    pub path_contains: Option<Vec<String>>,
}

#[async_trait]
impl RequestFilter for PolicyFilter {
    async fn filter_request(
        &self,
        ctx: &FilterContext,
        request: &mut JsonRpcRequest,
    ) -> Result<FilterAction> {
        if request.method != "tools/call" {
            return Ok(FilterAction::Continue);
        }

        let params: CallToolParams = serde_json::from_value(
            request.params.clone().unwrap_or_default()
        )?;

        for rule in &self.rules {
            if rule.matches(&params.name, &ctx.identity) {
                match rule.action {
                    PolicyAction::Deny => {
                        return Ok(FilterAction::Block(JsonRpcError {
                            code: error_codes::AUTHORIZATION_DENIED,
                            message: "Request blocked by policy".into(),
                            data: None,
                        }));
                    }
                    PolicyAction::Allow => continue,
                }
            }
        }

        Ok(FilterAction::Continue)
    }
}

// Redaction filter - mask sensitive data
pub struct RedactionFilter {
    patterns: Vec<Regex>,
}

#[async_trait]
impl RequestFilter for RedactionFilter {
    async fn filter_request(
        &self,
        _ctx: &FilterContext,
        request: &mut JsonRpcRequest,
    ) -> Result<FilterAction> {
        if let Some(params) = &mut request.params {
            *params = self.redact_value(params.clone());
        }
        Ok(FilterAction::Modify)
    }
}

impl RedactionFilter {
    fn redact_value(&self, value: Value) -> Value {
        match value {
            Value::String(s) => {
                let mut redacted = s;
                for pattern in &self.patterns {
                    redacted = pattern.replace_all(&redacted, "[REDACTED]").into();
                }
                Value::String(redacted)
            }
            Value::Object(map) => {
                Value::Object(map.into_iter()
                    .map(|(k, v)| (k, self.redact_value(v)))
                    .collect())
            }
            Value::Array(arr) => {
                Value::Array(arr.into_iter().map(|v| self.redact_value(v)).collect())
            }
            other => other,
        }
    }
}
```

---

## Workflow Engine

```rust
// colloid-core/src/workflow/mod.rs

use minijinja::{Environment, Value as JinjaValue};

pub struct WorkflowEngine {
    env: Environment<'static>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Workflow {
    pub name: String,
    pub description: Option<String>,
    pub steps: Vec<WorkflowStep>,
    pub outputs: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkflowStep {
    pub id: String,
    pub tool: String,
    pub inputs: HashMap<String, String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub condition: Option<String>,
    pub timeout: Option<Duration>,
    pub on_error: Option<ErrorHandler>,
}

#[derive(Debug, Clone, Deserialize)]
pub enum ErrorHandler {
    Continue,
    Retry { max_attempts: u32, delay: Duration },
    Abort,
}

pub struct WorkflowContext {
    pub input: Value,
    pub steps: HashMap<String, StepResult>,
}

impl WorkflowEngine {
    pub async fn execute(
        &self,
        workflow: &Workflow,
        input: Value,
        gateway: &Gateway,
        session: &Session,
    ) -> Result<Value> {
        let mut ctx = WorkflowContext {
            input,
            steps: HashMap::new(),
        };

        // Build dependency graph
        let execution_order = self.topological_sort(&workflow.steps)?;

        // Execute steps in order (parallel where possible)
        for batch in execution_order {
            let futures: Vec<_> = batch
                .iter()
                .filter(|step| self.should_execute(step, &ctx))
                .map(|step| self.execute_step(step, &ctx, gateway, session))
                .collect();

            let results = futures::future::join_all(futures).await;

            for (step_id, result) in results {
                ctx.steps.insert(step_id, result?);
            }
        }

        // Build outputs
        self.build_outputs(workflow, &ctx)
    }

    async fn execute_step(
        &self,
        step: &WorkflowStep,
        ctx: &WorkflowContext,
        gateway: &Gateway,
        session: &Session,
    ) -> (String, Result<StepResult>) {
        // Interpolate inputs
        let mut resolved_inputs = HashMap::new();
        for (key, template) in &step.inputs {
            let value = self.render_template(template, ctx)?;
            resolved_inputs.insert(key.clone(), value);
        }

        // Execute tool
        let params = CallToolParams {
            name: step.tool.clone(),
            arguments: Some(serde_json::to_value(resolved_inputs)?),
        };

        let result = match step.timeout {
            Some(timeout) => {
                tokio::time::timeout(
                    timeout,
                    gateway.handle_tools_call(session, params),
                ).await.map_err(|_| CoreError::Timeout(timeout))?
            }
            None => gateway.handle_tools_call(session, params).await,
        };

        (step.id.clone(), result.map(|r| StepResult { result: r }))
    }

    fn render_template(&self, template: &str, ctx: &WorkflowContext) -> Result<Value> {
        let tmpl = self.env.get_template(template)?;
        let jinja_ctx = JinjaValue::from_serializable(&ctx);
        let rendered = tmpl.render(jinja_ctx)?;
        Ok(serde_json::from_str(&rendered)?)
    }
}
```

---

## Secret Management

```rust
// colloid-server/src/secrets/mod.rs

use aes_gcm::{Aes256Gcm, Key, Nonce};
use aes_gcm::aead::{Aead, NewAead};

#[async_trait]
pub trait SecretProvider: Send + Sync {
    async fn get(&self, path: &str) -> Result<String>;
    async fn set(&self, path: &str, value: &str) -> Result<()>;
    async fn delete(&self, path: &str) -> Result<()>;
    async fn list(&self, prefix: &str) -> Result<Vec<String>>;
}

pub struct SecretStore {
    providers: Vec<Box<dyn SecretProvider>>,
    encryption_key: Key<Aes256Gcm>,
}

impl SecretStore {
    pub async fn get(&self, path: &str) -> Result<String> {
        for provider in &self.providers {
            if let Ok(encrypted) = provider.get(path).await {
                return self.decrypt(&encrypted);
            }
        }
        Err(ServerError::SecretNotFound(path.to_string()))
    }

    pub async fn set(&self, path: &str, value: &str) -> Result<()> {
        let encrypted = self.encrypt(value)?;
        // Store in first provider
        self.providers[0].set(path, &encrypted).await
    }

    fn encrypt(&self, plaintext: &str) -> Result<String> {
        let cipher = Aes256Gcm::new(&self.encryption_key);
        let nonce = Nonce::from_slice(&rand::random::<[u8; 12]>());
        let ciphertext = cipher.encrypt(nonce, plaintext.as_bytes())?;

        // Encode as base64: nonce || ciphertext
        let mut combined = nonce.to_vec();
        combined.extend(ciphertext);
        Ok(base64::encode(combined))
    }

    fn decrypt(&self, encrypted: &str) -> Result<String> {
        let combined = base64::decode(encrypted)?;
        let (nonce_bytes, ciphertext) = combined.split_at(12);

        let cipher = Aes256Gcm::new(&self.encryption_key);
        let nonce = Nonce::from_slice(nonce_bytes);
        let plaintext = cipher.decrypt(nonce, ciphertext)?;

        Ok(String::from_utf8(plaintext)?)
    }
}

// File-based provider (encrypted at rest)
pub struct FileSecretProvider {
    path: PathBuf,
}

#[async_trait]
impl SecretProvider for FileSecretProvider {
    async fn get(&self, key: &str) -> Result<String> {
        let secrets: HashMap<String, String> = self.load().await?;
        secrets.get(key)
            .cloned()
            .ok_or_else(|| ServerError::SecretNotFound(key.to_string()))
    }
}

// HashiCorp Vault provider
pub struct VaultSecretProvider {
    client: vaultrs::Client,
    mount: String,
}

#[async_trait]
impl SecretProvider for VaultSecretProvider {
    async fn get(&self, path: &str) -> Result<String> {
        let secret: HashMap<String, String> = vaultrs::kv2::read(
            &self.client,
            &self.mount,
            path,
        ).await?;
        secret.get("value")
            .cloned()
            .ok_or_else(|| ServerError::SecretNotFound(path.to_string()))
    }
}
```

---

## Auto-Config Clients

```rust
// colloid/src/handlers/config.rs

use axum::{extract::Query, Json};

#[derive(Debug, Deserialize)]
pub struct ConfigQuery {
    pub token: Option<String>,
}

pub async fn claude_desktop_config(
    State(state): State<AppState>,
    Query(query): Query<ConfigQuery>,
    identity: Option<Identity>,
) -> Result<Json<Value>, ApiError> {
    let gateway_url = &state.config.server.public_url;

    // Generate or use provided token
    let auth_header = match query.token {
        Some(token) => format!("Bearer {}", token),
        None => {
            if let Some(id) = identity {
                let token = state.auth.generate_token(&id).await?;
                format!("Bearer {}", token)
            } else {
                return Err(ApiError::Unauthorized);
            }
        }
    };

    Ok(Json(json!({
        "mcpServers": {
            "colloid": {
                "url": format!("{}/mcp/sse", gateway_url),
                "transport": "sse",
                "headers": {
                    "Authorization": auth_header,
                    "X-Client-Type": "claude-desktop"
                }
            }
        }
    })))
}

pub async fn cursor_config(
    State(state): State<AppState>,
    Query(query): Query<ConfigQuery>,
) -> Result<Json<Value>, ApiError> {
    // Similar to claude_desktop but with Cursor-specific format
    Ok(Json(json!({
        "mcp": {
            "servers": [{
                "name": "colloid",
                "url": format!("{}/mcp", state.config.server.public_url),
                "apiKey": query.token.unwrap_or_default()
            }]
        }
    })))
}

// Router setup
pub fn config_routes() -> Router<AppState> {
    Router::new()
        .route("/config/claude-desktop", get(claude_desktop_config))
        .route("/config/cursor", get(cursor_config))
        .route("/config/vscode", get(vscode_config))
        .route("/config/cline", get(cline_config))
        .route("/config/generic", get(generic_config))
}
```

---

## OpenTelemetry Integration

```rust
// colloid-admin/src/telemetry/mod.rs

use opentelemetry::{
    global,
    sdk::{trace, Resource},
    KeyValue,
};
use opentelemetry_otlp::WithExportConfig;
use tracing_opentelemetry::OpenTelemetryLayer;
use tracing_subscriber::{layer::SubscriberExt, Registry};

pub fn init_telemetry(config: &TelemetryConfig) -> Result<()> {
    let resource = Resource::new(vec![
        KeyValue::new("service.name", config.service_name.clone()),
        KeyValue::new("service.version", env!("CARGO_PKG_VERSION")),
    ]);

    // Traces
    if config.traces.enabled {
        let tracer = opentelemetry_otlp::new_pipeline()
            .tracing()
            .with_exporter(
                opentelemetry_otlp::new_exporter()
                    .tonic()
                    .with_endpoint(&config.traces.endpoint),
            )
            .with_trace_config(
                trace::config()
                    .with_resource(resource.clone())
                    .with_sampler(trace::Sampler::TraceIdRatioBased(
                        config.traces.sampling_ratio,
                    )),
            )
            .install_batch(opentelemetry::runtime::Tokio)?;

        let telemetry_layer = OpenTelemetryLayer::new(tracer);

        let subscriber = Registry::default()
            .with(telemetry_layer)
            .with(tracing_subscriber::fmt::layer());

        tracing::subscriber::set_global_default(subscriber)?;
    }

    // Metrics
    if config.metrics.enabled {
        let meter_provider = opentelemetry_otlp::new_pipeline()
            .metrics(opentelemetry::runtime::Tokio)
            .with_exporter(
                opentelemetry_otlp::new_exporter()
                    .tonic()
                    .with_endpoint(&config.metrics.endpoint),
            )
            .with_resource(resource.clone())
            .with_period(config.metrics.export_interval)
            .build()?;

        global::set_meter_provider(meter_provider);
    }

    Ok(())
}

// Instrumented handler
#[tracing::instrument(
    skip(state, request),
    fields(
        otel.kind = "server",
        mcp.method = %request.method,
        mcp.session_id = %session_id,
    )
)]
pub async fn handle_mcp_request(
    State(state): State<AppState>,
    session_id: &str,
    request: JsonRpcRequest,
) -> Result<JsonRpcResponse> {
    let meter = global::meter("colloid");
    let request_counter = meter.u64_counter("mcp.requests").init();
    let request_duration = meter.f64_histogram("mcp.request.duration").init();

    let start = Instant::now();

    let result = state.gateway.handle_request(session_id, request).await;

    // Record metrics
    let status = if result.is_ok() { "success" } else { "error" };
    request_counter.add(1, &[KeyValue::new("status", status)]);
    request_duration.record(
        start.elapsed().as_secs_f64(),
        &[KeyValue::new("method", request.method.clone())],
    );

    result
}
```

---

## OAuth 2.1 Authentication

```rust
// colloid-admin/src/auth/oauth2.rs

use openidconnect::{
    core::{CoreClient, CoreProviderMetadata},
    AuthorizationCode, ClientId, ClientSecret,
    CsrfToken, Nonce, PkceCodeChallenge, PkceCodeVerifier,
    Scope, TokenResponse,
};

pub struct OAuth2Provider {
    client: CoreClient,
    config: OAuth2Config,
}

#[derive(Debug, Clone)]
pub struct OAuth2Config {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub pkce_required: bool,
    pub dpop_enabled: bool,
    pub refresh_token_rotation: bool,
    pub access_token_lifetime: Duration,
    pub required_scopes: Vec<String>,
    pub audience: String,
}

impl OAuth2Provider {
    pub async fn new(config: OAuth2Config) -> Result<Self> {
        let provider_metadata = CoreProviderMetadata::discover_async(
            config.issuer.parse()?,
            async_http_client,
        ).await?;

        let client = CoreClient::from_provider_metadata(
            provider_metadata,
            ClientId::new(config.client_id.clone()),
            config.client_secret.clone().map(ClientSecret::new),
        );

        Ok(Self { client, config })
    }

    pub fn authorize_url(&self) -> (String, CsrfToken, Nonce, Option<PkceCodeVerifier>) {
        let mut auth_request = self.client
            .authorize_url(
                || CsrfToken::new_random(),
                || Nonce::new_random(),
            );

        // Add required scopes
        for scope in &self.config.required_scopes {
            auth_request = auth_request.add_scope(Scope::new(scope.clone()));
        }

        // PKCE (required in OAuth 2.1)
        let pkce_verifier = if self.config.pkce_required {
            let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
            auth_request = auth_request.set_pkce_challenge(pkce_challenge);
            Some(pkce_verifier)
        } else {
            None
        };

        let (url, csrf_token, nonce) = auth_request.url();
        (url.to_string(), csrf_token, nonce, pkce_verifier)
    }

    pub async fn exchange_code(
        &self,
        code: AuthorizationCode,
        pkce_verifier: Option<PkceCodeVerifier>,
        dpop_proof: Option<&str>,
    ) -> Result<TokenSet> {
        let mut token_request = self.client
            .exchange_code(code);

        if let Some(verifier) = pkce_verifier {
            token_request = token_request.set_pkce_verifier(verifier);
        }

        // DPoP support (sender-constrained tokens)
        if self.config.dpop_enabled {
            if let Some(proof) = dpop_proof {
                token_request = token_request
                    .add_extra_param("dpop", proof);
            }
        }

        let token_response = token_request
            .request_async(async_http_client)
            .await?;

        Ok(TokenSet {
            access_token: token_response.access_token().secret().clone(),
            refresh_token: token_response.refresh_token()
                .map(|t| t.secret().clone()),
            expires_in: token_response.expires_in(),
            token_type: "DPoP".to_string(), // or "Bearer"
        })
    }

    pub async fn validate_token(&self, token: &str) -> Result<Identity> {
        // Validate JWT signature and claims
        let claims = self.verify_jwt(token).await?;

        // Check audience
        if claims.aud != self.config.audience {
            return Err(AuthError::InvalidAudience);
        }

        // Check expiry
        if claims.exp < chrono::Utc::now().timestamp() {
            return Err(AuthError::TokenExpired);
        }

        // Check required scopes
        let token_scopes: HashSet<_> = claims.scope.split(' ').collect();
        for required in &self.config.required_scopes {
            if !token_scopes.contains(required.as_str()) {
                return Err(AuthError::InsufficientScope);
            }
        }

        Ok(Identity {
            subject: claims.sub,
            roles: claims.roles.unwrap_or_default(),
            scopes: claims.scope.split(' ').map(String::from).collect(),
            ..Default::default()
        })
    }
}
```

---

## Common Tasks (Updated)

### Adding a New Runtime Type

1. Implement `Runtime` trait in `colloid-server/src/runtime/`
2. Add security configuration (for container: seccomp, capabilities)
3. Add secret injection support
4. Add circuit breaker integration
5. Add to runtime factory
6. Update config parsing
7. Write integration tests

### Adding a New Filter

1. Implement `RequestFilter` or `ResponseFilter` trait
2. Add configuration parsing
3. Register in filter pipeline
4. Write tests with various input patterns
5. Document filter behavior

### Adding a New Secret Provider

1. Implement `SecretProvider` trait in `colloid-server/src/secrets/`
2. Handle connection/authentication
3. Implement caching if needed
4. Add to provider chain
5. Write integration tests
