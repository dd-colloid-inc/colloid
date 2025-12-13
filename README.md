<p align="center">
  <img src="./colloid.png" alt="Colloid Logo" width="64">
</p>

# Colloid

> *Evenly distributed MCP gateway*

An enterprise-grade API gateway for the [Model Context Protocol (MCP)](https://modelcontextprotocol.io), written in Rust.

## What is Colloid?

Colloid sits between your LLM applications and MCP servers, providing centralized management, security, and orchestration. Like a colloid in chemistry where particles are evenly distributed throughout a medium, Colloid distributes your requests seamlessly across multiple MCP servers.

```
┌─────────────┐     ┌─────────────────┐     ┌─────────────────┐
│   Clients   │     │     Colloid     │     │  MCP Servers    │
│             │     │                 │     │                 │
│ Claude      │────>│ • Authenticate  │────>│ GitHub MCP      │
│ Desktop     │     │ • Authorize     │     │ Slack MCP       │
│             │<────│ • Route         │<────│ Database MCP    │
│ Custom Apps │     │ • Aggregate     │     │ Custom MCP      │
│             │     │ • Monitor       │     │                 │
└─────────────┘     └─────────────────┘     └─────────────────┘
```

## Features

- **Tool Aggregation** - Combine tools from multiple servers with namespacing (`github:create_issue`)
- **Enterprise Security** - API Keys, RBAC, rate limiting, audit logging, SSRF protection
- **Resilience** - Circuit breakers, retries, timeouts, idempotency
- **Observability** - OpenTelemetry tracing, structured logging, health checks
- **Workflows** - Chain multiple tool calls into automated workflows
- **Multiple Runtimes** - Process (stdio), Container (Docker), Remote (HTTP proxy)

## Quick Start

### Prerequisites

- Rust 1.75+
- (Optional) Docker for container runtime

### Build

```bash
git clone https://github.com/your-org/colloid.git
cd colloid
cargo build --release
```

### Configuration

Create a `config.yaml` file:

```yaml
server:
  host: "0.0.0.0"
  port: 3000

auth:
  api_keys:
    # API keys must be at least 32 characters for security
    - key: "your-secure-api-key-at-least-32-characters-long"
      subject: "user@example.com"
      roles:
        - admin

rate_limit:
  requests_per_minute: 60
  burst: 10

servers:
  # Example: GitHub MCP Server
  - id: github
    command: npx
    args:
      - "-y"
      - "@modelcontextprotocol/server-github"
    env:
      GITHUB_TOKEN: "your-github-token"

  # Example: Filesystem MCP Server
  - id: filesystem
    command: npx
    args:
      - "-y"
      - "@modelcontextprotocol/server-filesystem"
      - "/workspace"
```

### Run

```bash
# With configuration file
./target/release/colloid --config config.yaml

# Or use default configuration (development only)
./target/release/colloid
```

### Docker

```bash
# Build image
docker build -t colloid .

# Run with config
docker run -p 3000:3000 -v $(pwd)/config.yaml:/app/config.yaml colloid
```

## Usage

### Initialize Session

```bash
curl -X POST http://localhost:3000/mcp \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer your-secure-api-key-at-least-32-characters-long" \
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
curl -X POST http://localhost:3000/mcp \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer your-secure-api-key-at-least-32-characters-long" \
  -d '{"jsonrpc": "2.0", "id": 2, "method": "tools/list"}'
```

### Call a Tool

Tools are namespaced by server ID (`server:tool`):

```bash
curl -X POST http://localhost:3000/mcp \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer your-secure-api-key-at-least-32-characters-long" \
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
curl -X POST http://localhost:3000/mcp \
  -H "Authorization: Bearer your-api-key" \
  -H "X-Idempotency-Key: 550e8400-e29b-41d4-a716-446655440000" \
  -d '{"jsonrpc": "2.0", "id": 1, "method": "tools/call", ...}'
```

### Server-Sent Events (SSE)

For streaming responses:

```bash
curl -N http://localhost:3000/mcp/sse \
  -H "Authorization: Bearer your-api-key"
```

## API Endpoints

| Endpoint | Method | Auth | Description |
|----------|--------|------|-------------|
| `/health` | GET | No | Health check |
| `/servers` | GET | No | List registered MCP servers |
| `/config` | GET | No | List available client configurations |
| `/config/{client}` | GET | No | Get client-specific configuration |
| `/ui` | GET | No | Web UI |
| `/mcp` | POST | Yes | MCP JSON-RPC endpoint |
| `/mcp/sse` | GET | Yes | Server-Sent Events stream |
| `/v1/mcp` | POST | Yes | Versioned MCP endpoint |
| `/v1/mcp/sse` | GET | Yes | Versioned SSE endpoint |

## Client Configuration

Colloid provides auto-generated configurations for popular MCP clients:

### Claude Desktop

```bash
curl http://localhost:3000/config/claude-desktop
```

Returns:
```json
{
  "mcpServers": {
    "colloid": {
      "url": "http://localhost:3000/mcp/sse",
      "transport": "sse"
    }
  }
}
```

### Cursor

```bash
curl http://localhost:3000/config/cursor
```

## Tool Namespacing

| Server | Original Tool | Gateway Tool |
|--------|--------------|--------------|
| github | `create_issue` | `github:create_issue` |
| slack | `send_message` | `slack:send_message` |
| database | `query` | `database:query` |

## Security

### API Key Requirements

- Minimum 32 characters (256 bits of entropy)
- Constant-time comparison to prevent timing attacks
- In production, API keys are required (no default keys)

### Security Headers

All responses include security headers:
- `X-Content-Type-Options: nosniff`
- `X-Frame-Options: DENY`
- `X-XSS-Protection: 1; mode=block`
- `Content-Security-Policy: default-src 'none'`
- `Cache-Control: no-store`

### SSRF Protection

Remote runtime validates URLs to prevent SSRF attacks:
- Blocks private IP addresses (10.x, 192.168.x, 127.x, etc.)
- Blocks cloud metadata endpoints (169.254.169.254)
- Only allows http/https schemes

### Request Limits

- Maximum body size: 1MB
- Rate limiting: Configurable per-user limits

## Workflows

Chain multiple tool calls into automated workflows:

```bash
curl -X POST http://localhost:3000/mcp \
  -H "Authorization: Bearer your-api-key" \
  -d '{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "workflows/list"
  }'
```

## Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `RUST_LOG` | Log level filter | `colloid=info` |
| `CONFIG_PATH` | Config file path | `config.yaml` |

## Documentation

### User Guides

| Document | Description |
|----------|-------------|
| [Configuration](docs/CONFIGURATION.md) | All configuration options and examples |
| [Runtimes](docs/RUNTIMES.md) | Process, Container, and Remote runtime types |
| [Security](docs/SECURITY.md) | Authentication (API Key, JWT, OAuth 2.1, DPoP), RBAC |
| [API Reference](docs/API.md) | HTTP endpoints and MCP protocol methods |
| [Workflows](docs/WORKFLOWS.md) | Workflow engine and orchestration |
| [Observability](docs/OBSERVABILITY.md) | Metrics, tracing, and logging |
| [Deployment](docs/DEPLOYMENT.md) | Docker, Kubernetes, and production deployment |

### Developer Guides

| Document | Description |
|----------|-------------|
| [ARCHITECTURE.md](ARCHITECTURE.md) | System design and technical details |
| [CLAUDE.md](CLAUDE.md) | Developer guide and code patterns |
| [INDEX.md](INDEX.md) | Full documentation index |

## License

Apache License 2.0

## References

- [MCP Specification](https://modelcontextprotocol.io/specification/2025-06-18)
- [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
