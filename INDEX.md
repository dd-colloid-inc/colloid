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
│  Layer 1: Ingress      - HTTP/SSE, Security Headers, Auth, CORS │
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
| `colloid-operator` | Kubernetes CRDs for McpServer resources |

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
| `/review` | Code review checklist |
| `/docs` | Generate documentation |

## Quick Links

### Getting Started
1. [Prerequisites](README.md#prerequisites)
2. [Build](README.md#build)
3. [Configuration](README.md#configuration)
4. [Run](README.md#run)

### API Reference
- [Endpoints](README.md#api-endpoints)
- [Tool Namespacing](README.md#tool-namespacing)
- [Error Codes](ARCHITECTURE.md#error-codes)

### Security
- [API Key Requirements](README.md#api-key-requirements)
- [Security Headers](README.md#security-headers)
- [SSRF Protection](README.md#ssrf-protection)
- [Threat Model](ARCHITECTURE.md#threat-model)

### Operations
- [Health Checks](README.md#api-endpoints)
- [Docker](README.md#docker)
- [Workflows](README.md#workflows)

## References

- [MCP Specification (2025-06-18)](https://modelcontextprotocol.io/specification/2025-06-18)
- [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
- [OAuth 2.1](https://oauth.net/2.1/)
- [OpenTelemetry](https://opentelemetry.io/)
