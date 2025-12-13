# API Reference

Complete API documentation for Colloid MCP Gateway.

## Overview

Colloid exposes two types of endpoints:
1. **HTTP REST endpoints** - Health, configuration, server management
2. **MCP JSON-RPC endpoint** - Model Context Protocol operations

---

## HTTP Endpoints

### Health Check

Check gateway health status.

```http
GET /health
```

**Response:**
```json
{
  "status": "healthy",
  "version": "0.1.0"
}
```

**Status Codes:**
- `200` - Healthy
- `503` - Unhealthy

---

### Metrics

Prometheus-compatible metrics endpoint.

```http
GET /metrics
```

**Response:**
```prometheus
# HELP colloid_requests_total Total number of MCP requests
# TYPE colloid_requests_total counter
colloid_requests_total 1234

# HELP colloid_requests_success_total Total successful requests
# TYPE colloid_requests_success_total counter
colloid_requests_success_total 1200

# HELP colloid_requests_error_total Total failed requests
# TYPE colloid_requests_error_total counter
colloid_requests_error_total 34

# HELP colloid_tool_calls_total Total tool executions
# TYPE colloid_tool_calls_total counter
colloid_tool_calls_total 567

# HELP colloid_rate_limit_rejections_total Total rate limit rejections
# TYPE colloid_rate_limit_rejections_total counter
colloid_rate_limit_rejections_total 12
```

---

### List Servers

List all registered MCP servers.

```http
GET /servers
```

**Response:**
```json
{
  "servers": [
    {
      "id": "github",
      "status": "running"
    },
    {
      "id": "slack",
      "status": "running"
    }
  ]
}
```

---

### Client Configuration

Get auto-generated client configuration.

```http
GET /config
```

**Response:**
```json
{
  "clients": [
    "claude-desktop",
    "cursor",
    "vscode",
    "generic"
  ]
}
```

#### Claude Desktop Config

```http
GET /config/claude-desktop
```

**Response:**
```json
{
  "mcpServers": {
    "colloid": {
      "url": "http://localhost:3001/mcp/sse",
      "transport": "sse"
    }
  }
}
```

#### Cursor Config

```http
GET /config/cursor
```

#### Generic Config

```http
GET /config/generic
```

---

## MCP JSON-RPC Endpoint

All MCP operations use JSON-RPC 2.0 over HTTP POST.

```http
POST /mcp
Content-Type: application/json
X-API-Key: your-api-key
```

### Request Format

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "method_name",
  "params": {}
}
```

### Response Format

**Success:**
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {}
}
```

**Error:**
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "error": {
    "code": -32600,
    "message": "Invalid request"
  }
}
```

---

## MCP Methods

### initialize

Initialize MCP session and negotiate capabilities.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "initialize",
  "params": {
    "protocolVersion": "2025-06-18",
    "capabilities": {},
    "clientInfo": {
      "name": "my-client",
      "version": "1.0.0"
    }
  }
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "protocolVersion": "2025-06-18",
    "capabilities": {
      "tools": {},
      "workflows": {}
    },
    "serverInfo": {
      "name": "colloid",
      "version": "0.1.0"
    }
  }
}
```

---

### tools/list

List all available tools from all connected MCP servers.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/list"
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "result": {
    "tools": [
      {
        "name": "github:create_issue",
        "description": "Create a new issue in a GitHub repository",
        "inputSchema": {
          "type": "object",
          "properties": {
            "owner": { "type": "string" },
            "repo": { "type": "string" },
            "title": { "type": "string" },
            "body": { "type": "string" }
          },
          "required": ["owner", "repo", "title"]
        }
      },
      {
        "name": "github:list_commits",
        "description": "List commits in a repository",
        "inputSchema": {
          "type": "object",
          "properties": {
            "owner": { "type": "string" },
            "repo": { "type": "string" },
            "perPage": { "type": "integer" }
          },
          "required": ["owner", "repo"]
        }
      }
    ]
  }
}
```

---

### tools/call

Execute a tool.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "method": "tools/call",
  "params": {
    "name": "github:list_commits",
    "arguments": {
      "owner": "modelcontextprotocol",
      "repo": "servers",
      "perPage": 5
    }
  }
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "result": {
    "content": [
      {
        "type": "text",
        "text": "[{\"sha\": \"abc123\", \"message\": \"...\"}]"
      }
    ]
  }
}
```

---

### resources/list

List available resources from all connected MCP servers.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 4,
  "method": "resources/list"
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 4,
  "result": {
    "resources": [
      {
        "uri": "file:///workspace/README.md",
        "name": "README.md",
        "description": "Project readme file",
        "mimeType": "text/markdown"
      },
      {
        "uri": "github://repos/owner/repo",
        "name": "Repository",
        "description": "GitHub repository"
      }
    ]
  }
}
```

---

### resources/read

Read content from a resource.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 5,
  "method": "resources/read",
  "params": {
    "uri": "file:///workspace/README.md"
  }
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 5,
  "result": {
    "contents": [
      {
        "uri": "file:///workspace/README.md",
        "mimeType": "text/markdown",
        "text": "# Project Title\n\nDescription..."
      }
    ]
  }
}
```

---

### resources/templates/list

List resource templates for dynamic resource URIs.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 6,
  "method": "resources/templates/list"
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 6,
  "result": {
    "resourceTemplates": [
      {
        "uriTemplate": "github://repos/{owner}/{repo}/issues/{issue_number}",
        "name": "GitHub Issue",
        "description": "A GitHub issue"
      }
    ]
  }
}
```

---

### prompts/list

List available prompts from all connected MCP servers.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 7,
  "method": "prompts/list"
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 7,
  "result": {
    "prompts": [
      {
        "name": "github:code_review",
        "description": "Generate a code review for a PR",
        "arguments": [
          {
            "name": "pr_url",
            "description": "Pull request URL",
            "required": true
          },
          {
            "name": "focus_areas",
            "description": "Areas to focus on",
            "required": false
          }
        ]
      }
    ]
  }
}
```

---

### prompts/get

Get a prompt with arguments filled in.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 8,
  "method": "prompts/get",
  "params": {
    "name": "github:code_review",
    "arguments": {
      "pr_url": "https://github.com/owner/repo/pull/123",
      "focus_areas": "security,performance"
    }
  }
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 8,
  "result": {
    "description": "Code review for PR #123",
    "messages": [
      {
        "role": "user",
        "content": {
          "type": "text",
          "text": "Please review this pull request focusing on security and performance..."
        }
      }
    ]
  }
}
```

---

### workflows/list

List available workflows.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 4,
  "method": "workflows/list"
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 4,
  "result": {
    "workflows": [
      {
        "name": "create-pr-with-review",
        "description": "Create PR and request review"
      }
    ]
  }
}
```

---

### workflows/execute

Execute a workflow.

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 5,
  "method": "workflows/execute",
  "params": {
    "name": "create-pr-with-review",
    "arguments": {
      "repo": "owner/repo",
      "branch": "feature-branch",
      "reviewers": ["user1", "user2"]
    }
  }
}
```

---

## Tool Namespacing

Tools are namespaced by server ID to prevent collisions:

```
Original (from server):     create_issue
Namespaced (from gateway):  github:create_issue
```

| Server ID | Original Tool | Gateway Tool |
|-----------|---------------|--------------|
| github | `create_issue` | `github:create_issue` |
| github | `list_commits` | `github:list_commits` |
| slack | `send_message` | `slack:send_message` |
| filesystem | `read_file` | `filesystem:read_file` |

---

## Error Codes

### Standard JSON-RPC Errors

| Code | Name | Description |
|------|------|-------------|
| `-32700` | Parse Error | Invalid JSON |
| `-32600` | Invalid Request | Malformed request |
| `-32601` | Method Not Found | Unknown method |
| `-32602` | Invalid Params | Invalid parameters |
| `-32603` | Internal Error | Server error |

### MCP-Specific Errors

| Code | Name | Description |
|------|------|-------------|
| `-32002` | Server Not Initialized | MCP session not ready |

### Gateway-Specific Errors

| Code | Name | Description |
|------|------|-------------|
| `-32100` | Session Not Found | Gateway session expired |
| `-32101` | Server Not Found | Backend server unknown |
| `-32102` | Tool Not Found | Tool doesn't exist |
| `-32103` | Authorization Denied | RBAC check failed |
| `-32104` | Rate Limited | Too many requests |
| `-32105` | Timeout | Request timed out |
| `-32106` | Circuit Open | Backend unavailable |
| `-32107` | Validation Error | Input validation failed |

---

## Authentication

All MCP endpoints require authentication via `X-API-Key` header:

```bash
curl -X POST http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key-at-least-32-characters" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
```

### Error Response (401)

```http
HTTP/1.1 401 Unauthorized
Content-Length: 0
```

---

## Idempotency

Use `X-Idempotency-Key` header for safe retries:

```bash
curl -X POST http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key" \
  -H "X-Idempotency-Key: 550e8400-e29b-41d4-a716-446655440000" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{...}}'
```

- Same idempotency key returns cached response
- Keys expire after 24 hours
- Use UUID v4 for keys

---

## Server-Sent Events (SSE)

For streaming responses:

```bash
curl -N http://localhost:3001/mcp/sse \
  -H "X-API-Key: your-api-key"
```

**Event Format:**
```
event: message
data: {"jsonrpc":"2.0","id":1,"result":{...}}

event: message
data: {"jsonrpc":"2.0","id":2,"result":{...}}
```

---

## Rate Limiting

Rate limit information in response headers:

```http
HTTP/1.1 200 OK
X-RateLimit-Limit: 60
X-RateLimit-Remaining: 59
X-RateLimit-Reset: 1702483200
```

**Rate Limited Response (429):**
```http
HTTP/1.1 429 Too Many Requests
Retry-After: 45
X-RateLimit-Limit: 60
X-RateLimit-Remaining: 0
```

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "error": {
    "code": -32104,
    "message": "Rate limit exceeded"
  }
}
```

---

## Security Headers

All responses include security headers:

```http
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
X-XSS-Protection: 1; mode=block
Content-Security-Policy: default-src 'none'
Cache-Control: no-store
X-API-Version: v1
```

---

## API Versioning

API version is indicated in response header:

```http
X-API-Version: v1
```

Versioned endpoints:
- `/v1/mcp` - Version 1 MCP endpoint
- `/v1/mcp/sse` - Version 1 SSE endpoint

---

## Examples

### Complete Session Flow

```bash
# 1. Initialize
curl -X POST http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key" \
  -H "Content-Type: application/json" \
  -d '{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "initialize",
    "params": {
      "protocolVersion": "2025-06-18",
      "capabilities": {},
      "clientInfo": {"name": "curl", "version": "1.0"}
    }
  }'

# 2. List tools
curl -X POST http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc": "2.0", "id": 2, "method": "tools/list"}'

# 3. Call tool
curl -X POST http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key" \
  -H "Content-Type: application/json" \
  -d '{
    "jsonrpc": "2.0",
    "id": 3,
    "method": "tools/call",
    "params": {
      "name": "github:list_commits",
      "arguments": {
        "owner": "modelcontextprotocol",
        "repo": "servers",
        "perPage": 3
      }
    }
  }'
```

---

## See Also

- [Configuration Guide](CONFIGURATION.md) - API key configuration
- [Security Guide](SECURITY.md) - Authentication details
- [MCP Specification](https://modelcontextprotocol.io/specification/2025-06-18)
