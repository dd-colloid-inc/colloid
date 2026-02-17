# Colloid Development Guide

Development guide for Claude Code when working on Colloid (MCP Gateway).

> For architecture details, see [ARCHITECTURE.md](ARCHITECTURE.md).
> For usage and API, see [README.md](README.md).
> For documentation index, see [INDEX.md](INDEX.md).

---

## MANDATORY: Post-Task Checkpoints

**IMPORTANT**: After completing ANY code modification task, you MUST run these checkpoints:

```bash
cargo fmt && cargo clippy -- -D warnings && cargo test && cargo check
```

### Rules:
1. **Always run checkpoints** after modifying `.rs` files
2. **Fix all errors** before marking task complete
3. **Report results** to user with pass/fail status

---

## Skills & Commands

| Skill | Purpose |
|-------|---------|
| [mcp-protocol.md](.claude/skills/mcp-protocol.md) | MCP protocol types, messages, routing |
| [security.md](.claude/skills/security.md) | Auth, RBAC, audit patterns |
| [observability.md](.claude/skills/observability.md) | OpenTelemetry, metrics, logging |
| [testing.md](.claude/skills/testing.md) | Unit, integration, E2E test patterns |
| [container-runtime.md](.claude/skills/container-runtime.md) | Docker isolation, security policies |
| [rust-patterns.md](.claude/skills/rust-patterns.md) | Rust idioms, async patterns |

| Command | When to Use |
|---------|-------------|
| `/build` | Build with `--release`, specific crate, or all |
| `/test` | Run tests with coverage report |
| `/lint` | Fix formatting issues and clippy warnings |
| `/bench` | Measure performance of critical paths |
| `/add-runtime` | Create new server runtime (process/container/remote) |
| `/add-middleware` | Create new HTTP middleware layer |
| `/review` | Pre-commit code review checklist |
| `/docs` | Generate and open rustdoc |
| `/mcp-help` | Quick reference for MCP protocol |

---

## Build & Run

```bash
cargo build                                    # Build
cargo run -p colloid -- --config config.yaml   # Run
cargo test                                     # Test
cargo fmt && cargo clippy -- -D warnings       # Lint
RUST_LOG=colloid=debug cargo run               # Debug logging
```

---

## Project Structure

```
crates/
├── colloid/           # Main binary (handlers, middleware, config)
├── colloid-core/      # Protocol, transport, session, router, inspection, workflow
├── colloid-server/    # Server registry, runtime (process/container/remote), secrets, resilience
├── colloid-admin/     # Auth (OAuth2/JWT/API key), RBAC, audit, telemetry, idempotency
└── colloid-operator/  # Kubernetes operator (optional)
```

---

## Key Modules

### Error Handling
- Each crate has own error type with `thiserror`
- All errors map to JSON-RPC error codes (-32700 to -32107)

### Core Traits
| Trait | Purpose |
|-------|---------|
| `Transport` | Send/receive JSON-RPC messages. Use `request()` for atomic send+receive |
| `Runtime` | Start/stop MCP servers (process, container, remote) |
| `SecretProvider` | Get/set/delete secrets (Vault, AWS, file, memory) |
| `RequestFilter` | Inspect/modify/block requests |

### Resilience
- **Timeout**: `with_timeout(duration, operation)`
- **Retry**: Exponential backoff with `with_retry(config, operation)`
- **Circuit Breaker**: Fail-fast when backend is unhealthy

### Secret Management
- AES-256-GCM encryption at rest
- `encryption_key` **required** when `secrets.enabled = true` (validated at startup)
- `FileProvider` uses **atomic file writes** (write `.tmp` then `rename()`)
- Providers: `MemoryProvider`, `FileProvider`, `VaultProvider`, `AwsSecretsProvider`
- Key generation: `SecretStore::generate_key_hex()`

---

## MCP Call Inspection

Real-time policy enforcement for all MCP calls. See [docs/INSPECTION.md](docs/INSPECTION.md).

```yaml
# config.yaml
inspection:
  enabled: true
  policies:
    - name: block-dangerous-tools
      priority: 100
      bypass_roles: [admin]
      match:
        tools: ["system:*", "shell:*"]
      actions:
        - type: block
          message: "Tool not allowed"

    - name: redact-secrets
      match:
        all: true
      actions:
        - type: redact
          fields: [password, secret, api_key, token]
```

**Actions**: `block`, `redact`, `rate_limit`, `alert`, `log`, `transform`

---

## Common Tasks

### Adding a New MCP Method Handler
1. Add types to `colloid-core/src/protocol/messages.rs`
2. Add handler in `colloid/src/handlers/mcp.rs`
3. Write tests

### Adding a New Runtime Type
1. Implement `Runtime` trait in `colloid-server/src/runtime/`
2. Add circuit breaker integration
3. Update config parsing
4. Write tests

### Adding a New Auth Provider
1. Implement in `colloid-admin/src/auth/`
2. Add to auth middleware
3. Write tests

### Adding a New Secret Provider
1. Implement `SecretProvider` trait in `colloid-server/src/secrets/`
2. Write tests

### Adding a New Inspection Policy
1. Add matcher in `colloid-core/src/inspection/matcher.rs`
2. Add action in `colloid-core/src/inspection/actions.rs`
3. Update config parsing
4. Write tests

### Example: Adding a New Tool

**Input**: "Add a health check tool to colloid-core"

**Steps**:
```
1. Add type in colloid-core/src/protocol/messages.rs
2. Add handler in colloid/src/handlers/mcp.rs
3. Write test
4. Run checkpoints
```

**Expected Output**:
```
| Checkpoint | Status |
|------------|--------|
| cargo fmt  | ✅ Pass |
| clippy     | ✅ Pass |
| tests      | ✅ Pass (146 tests) |
| check      | ✅ Pass |
```

---

## Guidelines

### Security
- Validate all input with size/depth limits
- Never log tokens, secrets, or API keys
- Use TLS for all connections
- Apply RBAC before routing
- Use constant-time comparison for secrets
- Fail-closed on SSRF DNS resolution failure
- `env_clear()` before `envs()` in process runtime
- Scope idempotency keys per user, rate limiter keys per auth method

### Performance
- Use `Arc` for shared state
- Use `DashMap` for concurrent access (with per-entry `Mutex` for mutable values)
- Connection pooling for remote servers
- Use circuit breakers to fail fast
- Use `VecDeque` with capacity limits for bounded buffers
- Use `tokio::sync::mpsc` for async channels (never `std::sync::mpsc`)
- Use `AtomicI64` for unique JSON-RPC request IDs
