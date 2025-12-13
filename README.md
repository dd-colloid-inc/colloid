# Colloid

> *Evenly distributed MCP gateway*

An enterprise-grade API gateway for the [Model Context Protocol (MCP)](https://modelcontextprotocol.io), written in Rust.

## What is Colloid?

Colloid sits between your LLM applications and MCP servers, providing centralized management, security, and orchestration. Like a colloid in chemistry where particles are evenly distributed throughout a medium, Colloid distributes your requests seamlessly across multiple MCP servers.

```
┌─────────────┐     ┌─────────────────┐     ┌─────────────────┐
│   Clients   │     │     Colloid     │     │  MCP Servers    │
│             │     │                 │     │                 │
│ Claude      │────▶│ • Authenticate  │────▶│ GitHub MCP      │
│ Desktop     │     │ • Authorize     │     │ Slack MCP       │
│             │◀────│ • Route         │◀────│ Database MCP    │
│ Custom Apps │     │ • Aggregate     │     │ Custom MCP      │
│             │     │ • Monitor       │     │                 │
└─────────────┘     └─────────────────┘     └─────────────────┘
```

## Features

- **Tool Aggregation** - Combine tools from multiple servers with namespacing (`github:create_issue`)
- **Enterprise Security** - OIDC, JWT, API Keys, RBAC, rate limiting, audit logging
- **Resilience** - Circuit breakers, retries, timeouts, idempotency
- **Observability** - Prometheus metrics, structured logging, health checks
- **API Versioning** - URL and header-based versioning

## Quick Start

### Prerequisites

- Rust 1.75+

### Installation

```bash
git clone https://github.com/your-org/colloid.git
cd colloid
cargo build --release
```

### Configuration

Create `config/gateway.yaml`:

```yaml
server:
  host: "0.0.0.0"
  port: 8080

auth:
  api_keys:
    enabled: true
    header: "X-API-Key"

logging:
  level: "info"
  format: "json"
```

Create `config/servers.yaml`:

```yaml
servers:
  - id: github
    runtime:
      type: process
      command: "npx"
      args: ["-y", "@modelcontextprotocol/server-github"]
      env:
        GITHUB_TOKEN: "${GITHUB_TOKEN}"

  - id: filesystem
    runtime:
      type: process
      command: "npx"
      args: ["-y", "@modelcontextprotocol/server-filesystem", "/workspace"]
```

### Run

```bash
./target/release/colloid --config config/gateway.yaml
```

## Usage

### Initialize Session

```bash
curl -X POST http://localhost:8080/mcp \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-api-key" \
  -d '{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "initialize",
    "params": {
      "protocolVersion": "2025-06-18",
      "capabilities": {},
      "clientInfo": { "name": "my-app", "version": "1.0.0" }
    }
  }'
```

### List Tools

```bash
curl -X POST http://localhost:8080/mcp \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-api-key" \
  -d '{"jsonrpc": "2.0", "id": 2, "method": "tools/list"}'
```

### Call a Tool

Tools are namespaced by server ID (`server:tool`):

```bash
curl -X POST http://localhost:8080/mcp \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-api-key" \
  -d '{
    "jsonrpc": "2.0",
    "id": 3,
    "method": "tools/call",
    "params": {
      "name": "github:create_issue",
      "arguments": { "repo": "owner/repo", "title": "Bug report" }
    }
  }'
```

### Idempotent Requests

Use `X-Idempotency-Key` header for safe retries:

```bash
curl -X POST http://localhost:8080/mcp \
  -H "X-API-Key: your-api-key" \
  -H "X-Idempotency-Key: 550e8400-e29b-41d4-a716-446655440000" \
  -d '{"jsonrpc": "2.0", "id": 1, "method": "tools/call", ...}'
```

## API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/mcp` | POST | MCP JSON-RPC endpoint |
| `/v1/mcp` | POST | MCP v1 endpoint |
| `/v2/mcp` | POST | MCP v2 endpoint (with WebSocket) |
| `/mcp/sse` | GET | Server-Sent Events stream |
| `/health` | GET | Health check |
| `/ready` | GET | Readiness check |
| `/metrics` | GET | Prometheus metrics |

## Tool Namespacing

| Server | Original Tool | Gateway Tool |
|--------|--------------|--------------|
| github | `create_issue` | `github:create_issue` |
| slack | `send_message` | `slack:send_message` |
| database | `query` | `database:query` |

## Documentation

- [INDEX.md](INDEX.md) - Documentation index and navigation
- [ARCHITECTURE.md](ARCHITECTURE.md) - Technical design and system architecture
- [CLAUDE.md](CLAUDE.md) - Developer guide and code conventions

### Claude Code Integration

This project includes Claude Code skills and commands for AI-assisted development:

- **Skills** (`.claude/skills/`) - Domain knowledge for implementation:
  - `mcp-protocol.md` - MCP protocol types and handlers
  - `security.md` - Authentication and authorization patterns
  - `observability.md` - OpenTelemetry and metrics
  - `testing.md` - Test patterns and strategies
  - `container-runtime.md` - Docker container isolation
  - `rust-patterns.md` - Rust idioms and patterns

- **Commands** (`.claude/commands/`) - Development workflows:
  - `/build` - Build the project
  - `/test` - Run tests
  - `/lint` - Check code quality
  - `/add-middleware` - Add new HTTP middleware
  - `/add-runtime` - Add new server runtime
  - `/add-mcp-method` - Add MCP method handler
  - `/review` - Code review checklist
  - `/docs` - Generate documentation

## License

Apache License 2.0

## References

- [MCP Specification](https://modelcontextprotocol.io/specification/2025-06-18)
- [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
