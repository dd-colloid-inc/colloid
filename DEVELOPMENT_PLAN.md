# Colloid Development Plan

Development plan untuk menyelesaikan implementasi Colloid MCP Gateway dari 70% ke 100%.

## Current Status

| Phase | Progress | Priority |
|-------|----------|----------|
| Phase 1: Core | 64% (7/11) | High |
| Phase 2: Security | 50% (4/8) | Critical |
| Phase 3: Production | 92% (11/12) | Medium |
| Phase 4: Advanced | 67% (6/9) | Low |

---

## Sprint 1: Complete Phase 1 Core (Priority: HIGH)

**Goal**: Fungsionalitas dasar MCP gateway berjalan sempurna

### 1.1 Tool Aggregation (tools/list)
**File**: `crates/colloid/src/handlers/mcp.rs`
**Effort**: 2-3 hours

```
Tasks:
- [ ] Query tools dari setiap registered server
- [ ] Namespace tools dengan format "server:tool"
- [ ] Aggregate ke single response
- [ ] Cache tool list per session
- [ ] Add tests
```

### 1.2 Input Validation
**File**: `crates/colloid-core/src/protocol/validation.rs` (NEW)
**Effort**: 3-4 hours

```
Tasks:
- [ ] Add validator crate to Cargo.toml
- [ ] Create CallToolParams validation
- [ ] Implement JSON depth check (max 10)
- [ ] Implement size limit (max 1MB)
- [ ] Tool name regex validation
- [ ] Add tests
```

### 1.3 Remote HTTP Runtime
**File**: `crates/colloid-server/src/runtime/remote.rs` (NEW)
**Effort**: 4-5 hours

```
Tasks:
- [ ] Create RemoteConfig struct
- [ ] Implement HTTP client transport
- [ ] Support SSE streaming
- [ ] Reconnection logic
- [ ] JSON-RPC proxying
- [ ] Add tests
```

### 1.4 Health Check Executor
**File**: `crates/colloid-server/src/resilience/health.rs`
**Effort**: 2-3 hours

```
Tasks:
- [ ] Create HealthChecker with polling interval
- [ ] Implement periodic health check loop
- [ ] Track health history
- [ ] Integrate with circuit breaker
- [ ] Add tests
```

**Sprint 1 Total**: ~12-15 hours

---

## Sprint 2: Complete Phase 2 Security (Priority: CRITICAL)

**Goal**: Enterprise-grade security features

### 2.1 JWT Validation
**File**: `crates/colloid-admin/src/auth/jwt.rs` (NEW)
**Effort**: 4-5 hours

```
Tasks:
- [ ] Add jsonwebtoken crate
- [ ] Create JwtValidator struct
- [ ] Implement signature validation (RS256, ES256)
- [ ] Claim validation (iss, aud, exp, iat)
- [ ] Scope extraction
- [ ] Add tests
```

### 2.2 OAuth 2.1 Provider
**File**: `crates/colloid-admin/src/auth/oauth2.rs` (NEW)
**Effort**: 8-10 hours

```
Tasks:
- [ ] Add openidconnect crate
- [ ] OIDC discovery
- [ ] Authorization URL generation with PKCE
- [ ] Token exchange
- [ ] Refresh token rotation
- [ ] DPoP support (optional)
- [ ] Add tests
```

### 2.3 Request Filtering
**File**: `crates/colloid-core/src/filter/mod.rs` (NEW)
**Effort**: 5-6 hours

```
Tasks:
- [ ] Create RequestFilter trait
- [ ] Create ResponseFilter trait
- [ ] FilterContext and FilterAction
- [ ] PolicyFilter implementation
- [ ] RedactionFilter implementation
- [ ] Wire into request pipeline
- [ ] Add tests
```

### 2.4 Idempotency Support
**File**: `crates/colloid-admin/src/idempotency/mod.rs` (NEW)
**Effort**: 3-4 hours

```
Tasks:
- [ ] Create IdempotencyStore with DashMap
- [ ] TTL-based cache expiration
- [ ] X-Idempotency-Key header parsing
- [ ] Middleware integration
- [ ] Add tests
```

**Sprint 2 Total**: ~20-25 hours

---

## Sprint 3: Complete Phase 3 Production (Priority: MEDIUM)

**Goal**: Production observability

### 3.1 OpenTelemetry Instrumentation
**File**: `crates/colloid-admin/src/telemetry/mod.rs`
**Effort**: 4-5 hours

```
Tasks:
- [ ] Add tracing spans to MCP handlers
- [ ] Instrument circuit breaker
- [ ] Instrument rate limiter
- [ ] Add custom metrics (request count, latency)
- [ ] Propagate trace context
- [ ] Add tests
```

**Sprint 3 Total**: ~4-5 hours

---

## Sprint 4: Complete Phase 4 Advanced (Priority: LOW)

**Goal**: Advanced enterprise features

### 4.1 Workflow Handler Integration
**File**: `crates/colloid/src/handlers/mcp.rs`
**Effort**: 3-4 hours

```
Tasks:
- [ ] Add workflows/execute method
- [ ] Load workflow definitions from config
- [ ] Wire WorkflowEngine to handler
- [ ] Add tests
```

### 4.2 Kubernetes Operator Controller
**File**: `crates/colloid-operator/` (NEW CRATE)
**Effort**: 15-20 hours

```
Tasks:
- [ ] Create new crate with kube-rs
- [ ] Implement reconciliation loop
- [ ] Watch MCPServer CRDs
- [ ] Create/update server instances
- [ ] Health monitoring
- [ ] Add tests
```

### 4.3 gVisor Isolation (Optional)
**File**: `crates/colloid-server/src/runtime/container.rs`
**Effort**: 3-4 hours

```
Tasks:
- [ ] Add runsc runtime support
- [ ] Container config for gVisor
- [ ] Runtime detection
- [ ] Add tests
```

**Sprint 4 Total**: ~21-28 hours

---

## Implementation Order (Recommended)

```
Week 1: Sprint 1 (Core)
├── Day 1-2: Tool Aggregation + Input Validation
├── Day 3-4: Remote HTTP Runtime
└── Day 5: Health Check Executor

Week 2-3: Sprint 2 (Security)
├── Day 1-2: JWT Validation
├── Day 3-5: OAuth 2.1 Provider
├── Day 6-7: Request Filtering
└── Day 8: Idempotency Support

Week 4: Sprint 3 + Sprint 4
├── Day 1-2: OpenTelemetry Instrumentation
├── Day 3: Workflow Handler Integration
└── Day 4-5: Kubernetes Operator (if needed)
```

---

## Quick Wins (Can be done immediately)

### 1. Fix tools/list (30 min)
```rust
// crates/colloid/src/handlers/mcp.rs
fn handle_tools_list(state: &AppState, _request: &JsonRpcRequest) -> JsonRpcResponse {
    let mut tools = Vec::new();

    for server_id in state.servers.list() {
        if let Some(server) = state.servers.get(&server_id) {
            // TODO: Query server for tools via transport
            // For now, return server metadata
        }
    }

    JsonRpcRequest::new("1", "tools/list")
        .success(json!({ "tools": tools }))
}
```

### 2. Add Input Validation (1 hour)
```rust
// crates/colloid-core/src/protocol/validation.rs
use validator::Validate;

#[derive(Validate)]
pub struct CallToolParams {
    #[validate(length(min = 3, max = 256))]
    #[validate(regex = "^[a-zA-Z][a-zA-Z0-9_]*:[a-zA-Z][a-zA-Z0-9_]*$")]
    pub name: String,

    #[validate(custom = "validate_arguments")]
    pub arguments: Option<Value>,
}
```

### 3. Add Idempotency Store (1 hour)
```rust
// crates/colloid-admin/src/idempotency/mod.rs
pub struct IdempotencyStore {
    cache: DashMap<String, (Instant, JsonRpcResponse)>,
    ttl: Duration,
}
```

---

## Dependencies to Add

```toml
# Cargo.toml workspace dependencies

# For JWT validation
jsonwebtoken = "9"

# For OAuth 2.1
openidconnect = "3"

# For input validation
validator = { version = "0.18", features = ["derive"] }
lazy_static = "1"
regex = "1"

# For Kubernetes operator (optional)
kube = { version = "0.87", features = ["runtime", "derive"] }
k8s-openapi = { version = "0.20", features = ["v1_28"] }
```

---

## Testing Strategy

### Unit Tests
- Each new module must have >80% coverage
- Use mock transports for runtime tests
- Use mock HTTP for OAuth tests

### Integration Tests
```
tests/
├── integration/
│   ├── tool_aggregation_test.rs
│   ├── auth_flow_test.rs
│   ├── filter_pipeline_test.rs
│   └── workflow_execution_test.rs
```

### E2E Tests
```bash
# Docker compose with real MCP servers
docker-compose -f tests/e2e/docker-compose.yml up
cargo test --features e2e
```

---

## Definition of Done

Each feature is complete when:
- [ ] Implementation compiles without warnings
- [ ] Unit tests pass with >80% coverage
- [ ] `cargo clippy -- -D warnings` passes
- [ ] `cargo fmt --check` passes
- [ ] Documentation updated
- [ ] ARCHITECTURE.md checkbox marked

---

## Contacts

- **Architecture Questions**: See ARCHITECTURE.md
- **Code Patterns**: See CLAUDE.md
- **MCP Protocol**: See .claude/skills/mcp-protocol.md
