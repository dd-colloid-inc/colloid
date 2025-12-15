# Client Examples

Example clients for interacting with Colloid MCP Gateway.

## Overview

This guide provides working examples in multiple languages to help you integrate with Colloid.

| Client | Language | Features |
|--------|----------|----------|
| [Shell (curl)](#shell-curl) | Bash | Simple testing, scripting |
| [Python (Sync)](#python-sync) | Python | requests-based, blocking |
| [Python (Async)](#python-async) | Python | aiohttp-based, concurrent |

---

## Prerequisites

1. Start the Colloid gateway:
   ```bash
   cargo run -p colloid
   ```

2. (Optional) For container runtime testing, build the echo server:
   ```bash
   docker build -t mcp-echo-server:latest tests/mcp-echo-server/
   ```

---

## Authentication

All clients use the `X-API-Key` header for authentication:

```bash
curl -H "X-API-Key: your-api-key" http://localhost:3001/mcp
```

Configure API keys in `config.yaml`:

```yaml
auth:
  api_keys:
    - key: "your-secure-api-key-at-least-32-characters-long"
      subject: "user@example.com"
      roles:
        - admin
```

---

## Shell (curl)

Simple shell script using `curl` and `jq`.

### Location

```bash
examples/mcp_client.sh
```

### Usage

```bash
chmod +x examples/mcp_client.sh
./examples/mcp_client.sh
```

### Configuration

Set environment variables:

```bash
export COLLOID_URL="http://localhost:3001"
export COLLOID_API_KEY="test-api-key-for-development-32chars"
./examples/mcp_client.sh
```

### Example: Manual curl Requests

**Health Check:**
```bash
curl -s http://localhost:3001/health | jq .
```

**List Servers:**
```bash
curl -s http://localhost:3001/servers \
  -H "X-API-Key: your-api-key" | jq .
```

**Initialize Session:**
```bash
curl -s -X POST http://localhost:3001/mcp \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-api-key" \
  -H "X-Session-ID: $(uuidgen)" \
  -d '{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "initialize",
    "params": {
      "protocolVersion": "2025-06-18",
      "capabilities": {},
      "clientInfo": {"name": "curl-client", "version": "1.0.0"}
    }
  }' | jq .
```

**List Tools:**
```bash
curl -s -X POST http://localhost:3001/mcp \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-api-key" \
  -H "X-Session-ID: your-session-id" \
  -d '{
    "jsonrpc": "2.0",
    "id": 2,
    "method": "tools/list"
  }' | jq .
```

**Call Tool:**
```bash
curl -s -X POST http://localhost:3001/mcp \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-api-key" \
  -H "X-Session-ID: your-session-id" \
  -d '{
    "jsonrpc": "2.0",
    "id": 3,
    "method": "tools/call",
    "params": {
      "name": "echo:echo",
      "arguments": {"message": "Hello from curl!"}
    }
  }' | jq .
```

---

## Python (Sync)

Synchronous Python client using `requests` library.

### Location

```bash
examples/mcp_client.py
```

### Installation

```bash
pip install requests
```

### Usage

```bash
python examples/mcp_client.py
```

### Configuration

```bash
export COLLOID_URL="http://localhost:3001"
export COLLOID_API_KEY="your-api-key"
python examples/mcp_client.py
```

### Example: Using the Client Class

```python
from examples.mcp_client import MCPClient

# Create client
client = MCPClient("http://localhost:3001", "your-api-key")

# Health check
health = client.health_check()
print(health)  # {"status": "healthy"}

# List servers
servers = client.list_servers()
print(servers)  # ["echo", "github"]

# Initialize session
init_result = client.initialize()
print(init_result)

# List tools
tools = client.list_tools()
for tool in tools:
    print(f"  - {tool['name']}: {tool.get('description', '')}")

# Call a tool
result = client.call_tool("echo:echo", {"message": "Hello!"})
print(result)
```

---

## Python (Async)

Asynchronous Python client using `aiohttp` library with concurrent request support.

### Location

```bash
examples/mcp_client_async.py
```

### Installation

```bash
pip install aiohttp
```

### Usage

```bash
python examples/mcp_client_async.py
```

### Example: Using the Async Client

```python
import asyncio
from examples.mcp_client_async import AsyncMCPClient

async def main():
    async with AsyncMCPClient("http://localhost:3001", "your-api-key") as client:
        # Health check
        health = await client.health_check()
        print(health)

        # Initialize
        await client.initialize()

        # List tools
        tools = await client.list_tools()
        for tool in tools:
            print(f"  - {tool['name']}")

        # Concurrent tool calls
        results = await asyncio.gather(
            client.call_tool("echo:echo", {"message": "Call 1"}),
            client.call_tool("echo:echo", {"message": "Call 2"}),
            client.call_tool("echo:add", {"a": 10, "b": 20}),
        )
        for result in results:
            print(result)

asyncio.run(main())
```

### Benefits of Async Client

- **Concurrent Requests**: Execute multiple tool calls in parallel
- **Non-Blocking**: Better performance for I/O-bound operations
- **Scalable**: Suitable for high-throughput applications

---

## MCP Protocol Overview

### JSON-RPC Request Format

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "server_id:tool_name",
    "arguments": {}
  }
}
```

### JSON-RPC Response Format

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "content": [
      {
        "type": "text",
        "text": "Result content"
      }
    ]
  }
}
```

### Tool Namespacing

Tools are namespaced by server ID:

| Tool Name | Server | Description |
|-----------|--------|-------------|
| `echo:echo` | echo | Echo back the input message |
| `echo:add` | echo | Add two numbers |
| `echo:get_time` | echo | Get current UTC time |
| `github:create_issue` | github | Create a GitHub issue |
| `github:list_repos` | github | List repositories |

### Common Methods

| Method | Description |
|--------|-------------|
| `initialize` | Initialize MCP session |
| `tools/list` | List all available tools |
| `tools/call` | Call a specific tool |
| `resources/list` | List available resources |
| `resources/read` | Read a resource |

---

## Session Management

### Session Lifecycle

1. **Create Session**: Send `X-Session-ID` header with unique ID
2. **Initialize**: Call `initialize` method
3. **Use Session**: Call tools and resources
4. **Session Expiry**: Sessions expire after inactivity (default: 1 hour)

### Session Headers

| Header | Required | Description |
|--------|----------|-------------|
| `X-API-Key` | Yes | Authentication key |
| `X-Session-ID` | Yes | Unique session identifier |
| `Content-Type` | Yes | `application/json` |

---

## Example Output

Running `./examples/mcp_client.sh`:

```
============================================================
MCP Client Example (curl)
============================================================

Gateway URL: http://localhost:3001
Session ID:  a1b2c3d4-e5f6-7890-abcd-ef1234567890

----------------------------------------
1. Health Check
----------------------------------------
{
  "status": "healthy"
}

----------------------------------------
2. List Registered Servers
----------------------------------------
[
  "echo",
  "github"
]

----------------------------------------
3. Initialize MCP Session
----------------------------------------
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "protocolVersion": "2025-06-18",
    "serverInfo": {
      "name": "colloid",
      "version": "0.1.0"
    },
    "capabilities": {
      "tools": { "listChanged": true }
    }
  }
}

----------------------------------------
4. List Available Tools
----------------------------------------
{
  "jsonrpc": "2.0",
  "id": 2,
  "result": {
    "tools": [
      {
        "name": "echo:echo",
        "description": "Echo back the input message"
      },
      {
        "name": "echo:add",
        "description": "Add two numbers"
      },
      {
        "name": "echo:get_time",
        "description": "Get current UTC time"
      }
    ]
  }
}

----------------------------------------
5. Call Tool: echo:echo
----------------------------------------
{
  "jsonrpc": "2.0",
  "id": 3,
  "result": {
    "content": [
      {
        "type": "text",
        "text": "Echo: Hello from curl!"
      }
    ]
  }
}

----------------------------------------
6. Call Tool: echo:add
----------------------------------------
{
  "jsonrpc": "2.0",
  "id": 4,
  "result": {
    "content": [
      {
        "type": "text",
        "text": "100"
      }
    ]
  }
}

----------------------------------------
7. Call Tool: echo:get_time
----------------------------------------
{
  "jsonrpc": "2.0",
  "id": 5,
  "result": {
    "content": [
      {
        "type": "text",
        "text": "2025-12-15T08:30:00.000Z"
      }
    ]
  }
}

============================================================
Done!
============================================================
```

---

## Error Handling

### Common Error Codes

| Code | Name | Description |
|------|------|-------------|
| -32700 | Parse Error | Invalid JSON |
| -32600 | Invalid Request | Invalid JSON-RPC |
| -32601 | Method Not Found | Unknown method |
| -32602 | Invalid Params | Invalid parameters |
| -32603 | Internal Error | Server error |
| -32100 | Session Not Found | Invalid session ID |
| -32101 | Server Not Found | MCP server not available |
| -32102 | Tool Not Found | Unknown tool |
| -32104 | Rate Limited | Too many requests |

### Error Response Example

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "error": {
    "code": -32102,
    "message": "Tool not found: unknown:tool"
  }
}
```

### Handling Errors in Python

```python
try:
    result = client.call_tool("unknown:tool", {})
except Exception as e:
    print(f"Error: {e}")
```

---

## See Also

- [API Reference](API.md) - Full API documentation
- [Configuration Guide](CONFIGURATION.md) - Configuration options
- [Security Guide](SECURITY.md) - Authentication details
