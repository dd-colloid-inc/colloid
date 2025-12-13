# Colloid Documentation Index

Quick navigation for all Colloid documentation.

## Main Documents

| Document | Description |
|----------|-------------|
| [README.md](README.md) | Overview, quick start, usage examples |
| [ARCHITECTURE.md](ARCHITECTURE.md) | System design, security, resilience patterns |
| [CLAUDE.md](CLAUDE.md) | Developer guide, code patterns, implementation |

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                        Colloid Gateway                          │
│                                                                  │
│  Layer 1: Ingress      - HTTP/SSE, TLS, Auth (OAuth 2.1), CORS  │
│  Layer 2: Processing   - Filters, Workflows, Sessions           │
│  Layer 3: MCP Protocol - Tool/Resource/Prompt Routing, Secrets  │
│  Layer 4: Governance   - RBAC, Rate Limit, Audit, OpenTelemetry │
│  Layer 5: Servers      - Registry, Health, Pool, Resilience     │
│                                                                  │
│  Runtimes: Process | Container | Remote                         │
└─────────────────────────────────────────────────────────────────┘
```

## Crate Structure

| Crate | Responsibility |
|-------|----------------|
| `colloid` | HTTP server, handlers, middleware, client config generator |
| `colloid-core` | Protocol types, transport, session, routing, filters, workflows |
| `colloid-server` | Registry, runtimes (process/container/remote), health, secrets |
| `colloid-admin` | Auth (OAuth 2.1), RBAC, audit, rate limiting, OpenTelemetry |

## Claude Code Skills

Domain knowledge for AI-assisted development:

| Skill | Description | Key Topics |
|-------|-------------|------------|
| [mcp-protocol.md](.claude/skills/mcp-protocol.md) | MCP protocol implementation | JSON-RPC, tools, resources, prompts |
| [security.md](.claude/skills/security.md) | Security patterns | OAuth 2.1, JWT, RBAC, audit |
| [observability.md](.claude/skills/observability.md) | Monitoring & tracing | OpenTelemetry, Prometheus, health checks |
| [testing.md](.claude/skills/testing.md) | Test patterns | Unit, integration, E2E, mocking |
| [container-runtime.md](.claude/skills/container-runtime.md) | Container isolation | Docker, seccomp, resource limits |
| [rust-patterns.md](.claude/skills/rust-patterns.md) | Rust idioms | Error handling, async, traits |

## Claude Code Commands

Development workflows:

| Command | Description |
|---------|-------------|
| `/build` | Build project (debug/release) |
| `/test` | Run tests with options |
| `/lint` | Format and clippy checks |
| `/add-runtime` | Scaffold new server runtime |
| `/add-middleware` | Scaffold HTTP middleware |
| `/add-mcp-method` | Scaffold MCP method handler |
| `/review` | Code review checklist |
| `/docs` | Generate documentation |

## Feature Matrix

| Feature | Phase | Status | Documentation |
|---------|-------|--------|---------------|
| MCP Protocol (JSON-RPC 2.0) | 1 | ✅ Done | [mcp-protocol.md](.claude/skills/mcp-protocol.md) |
| HTTP/SSE Transport | 1 | ✅ Done | [ARCHITECTURE.md](ARCHITECTURE.md#session-lifecycle) |
| Session Management | 1 | ✅ Done | [CLAUDE.md](CLAUDE.md#session-management) |
| Tool Router (parser) | 1 | ✅ Done | [ARCHITECTURE.md](ARCHITECTURE.md#tool-aggregation--namespacing) |
| Tool Aggregation | 1 | ⚠️ Partial | tools/list returns empty |
| Process Runtime | 1 | ✅ Done | [add-runtime.md](.claude/commands/add-runtime.md) |
| Remote Runtime (HTTP) | 1 | ❌ Missing | Not implemented |
| API Key Auth | 1 | ✅ Done | [security.md](.claude/skills/security.md) |
| Health Check Types | 1 | ✅ Done | [observability.md](.claude/skills/observability.md) |
| Health Check Executor | 1 | ❌ Missing | Not implemented |
| Input Validation | 1 | ❌ Missing | Not implemented |
| Error Codes | 1 | ✅ Done | [ARCHITECTURE.md](ARCHITECTURE.md#error-codes) |
| OAuth 2.1 (PKCE, DPoP) | 2 | ❌ Missing | [ARCHITECTURE.md](ARCHITECTURE.md#oauth-21-authentication) |
| JWT Validation | 2 | ❌ Missing | Not implemented |
| RBAC | 2 | ✅ Done | [security.md](.claude/skills/security.md) |
| Rate Limiting | 2 | ✅ Done | [security.md](.claude/skills/security.md) |
| Audit Logging | 2 | ✅ Done | [security.md](.claude/skills/security.md) |
| Request Filtering | 2 | ❌ Missing | [ARCHITECTURE.md](ARCHITECTURE.md#request-filtering) |
| Secret Management | 2 | ✅ Done | [ARCHITECTURE.md](ARCHITECTURE.md#secret-management) |
| Idempotency | 2 | ❌ Missing | Not implemented |
| Circuit Breaker | 3 | ✅ Done | [CLAUDE.md](CLAUDE.md#circuit-breaker) |
| Retry with Backoff | 3 | ✅ Done | [CLAUDE.md](CLAUDE.md#retry) |
| Request Timeouts | 3 | ✅ Done | [CLAUDE.md](CLAUDE.md#timeout) |
| Connection Pooling | 3 | ✅ Done | colloid-server/src/pool.rs |
| Container Runtime | 3 | ✅ Done | [container-runtime.md](.claude/skills/container-runtime.md) |
| OpenTelemetry Config | 3 | ✅ Done | [observability.md](.claude/skills/observability.md) |
| OpenTelemetry Instrumentation | 3 | ❌ Missing | Not implemented |
| Auto-Config Clients | 3 | ✅ Done | [ARCHITECTURE.md](ARCHITECTURE.md#auto-config-clients) |
| API Versioning | 3 | ✅ Done | /v1/mcp routes |
| Graceful Shutdown | 3 | ✅ Done | main.rs |
| Docker Image | 3 | ✅ Done | Dockerfile |
| Helm Chart | 3 | ✅ Done | deploy/helm/ |
| Workflow Engine | 4 | ✅ Done | [ARCHITECTURE.md](ARCHITECTURE.md#workflow-engine) |
| Workflow Integration | 4 | ❌ Missing | Not wired to handlers |
| Seccomp Profiles | 4 | ✅ Done | container.rs |
| gVisor Isolation | 4 | ❌ Missing | Not implemented |
| Vault Integration | 4 | ✅ Done | secrets/mod.rs |
| AWS Secrets Manager | 4 | ✅ Done | secrets/mod.rs |
| Kubernetes CRDs | 4 | ✅ Done | deploy/operator/ |
| Kubernetes Operator | 4 | ❌ Missing | Controller not implemented |
| Web UI | 4 | ✅ Done | handlers/ui.rs |

### Progress Summary

| Phase | Done | Total | Progress |
|-------|------|-------|----------|
| Phase 1: Core | 7 | 11 | 64% |
| Phase 2: Security | 4 | 8 | 50% |
| Phase 3: Production | 11 | 12 | 92% |
| Phase 4: Advanced | 6 | 9 | 67% |
| **Overall** | **28** | **40** | **70%** |

## Quick Links

### Getting Started
1. [Prerequisites](README.md#prerequisites)
2. [Installation](README.md#installation)
3. [Configuration](README.md#configuration)
4. [Run](README.md#run)

### API Reference
- [Endpoints](README.md#api-endpoints)
- [Tool Namespacing](README.md#tool-namespacing)
- [Error Codes](ARCHITECTURE.md#error-codes)

### Security
- [Authentication](ARCHITECTURE.md#oauth-21-authentication)
- [Authorization (RBAC)](ARCHITECTURE.md#security-architecture)
- [Threat Model](ARCHITECTURE.md#threat-model)

### Operations
- [Health Checks](ARCHITECTURE.md#resilience-patterns)
- [Metrics](README.md#api-endpoints)
- [Configuration](README.md#configuration)

## References

- [MCP Specification (2025-06-18)](https://modelcontextprotocol.io/specification/2025-06-18)
- [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
- [OAuth 2.1](https://oauth.net/2.1/)
- [OpenTelemetry](https://opentelemetry.io/)
