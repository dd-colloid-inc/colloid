# MCP Client Examples

Example clients for interacting with Colloid MCP Gateway.

## Prerequisites

1. Start the Colloid gateway:
   ```bash
   cargo run -p colloid
   ```

2. Make sure the echo server container is built (for testing):
   ```bash
   docker build -t mcp-echo-server:latest tests/mcp-echo-server/
   ```

## Examples

### Shell (curl)

Simple example using `curl` and `jq`:

```bash
chmod +x mcp_client.sh
./mcp_client.sh
```

### Python (Sync)

Synchronous Python client using `requests`:

```bash
pip install requests
python mcp_client.py
```

### Python (Async)

Asynchronous Python client using `aiohttp`:

```bash
pip install aiohttp
python mcp_client_async.py
```

### Python (GitHub Operations)

GitHub-specific examples (create issue, get commits, search code):

```bash
pip install requests
python mcp_client_github.py
```

This example demonstrates:
- Create Issue (ticket)
- Get Commits
- List Repositories
- Get File Contents
- Search Code
- List Issues
- Create Pull Request

## Configuration

Set environment variables to customize:

| Variable | Default | Description |
|----------|---------|-------------|
| `COLLOID_URL` | `http://localhost:3001` | Gateway URL |
| `COLLOID_API_KEY` | `test-api-key-for-development-32chars` | API key |

Example:
```bash
export COLLOID_URL=http://gateway.example.com:3001
export COLLOID_API_KEY=your-api-key
python mcp_client.py
```

## Authentication

The gateway uses `X-API-Key` header for authentication:

```bash
curl -H "X-API-Key: your-api-key" http://localhost:3001/mcp
```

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

### Tool Naming Convention

Tools are namespaced by server ID:
- `echo:echo` - Echo tool on the echo server
- `echo:add` - Add tool on the echo server
- `github:create_issue` - Create issue on GitHub server

### Common Methods

| Method | Description |
|--------|-------------|
| `initialize` | Initialize MCP session |
| `tools/list` | List all available tools |
| `tools/call` | Call a specific tool |
| `resources/list` | List available resources |
| `resources/read` | Read a resource |

## Example Output

```
============================================================
MCP Client Example for Colloid Gateway
============================================================

Connecting to: http://localhost:3001
API Key: test-api-k...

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
4. List Available Tools
----------------------------------------
  - echo:echo: Echo back the input message
  - echo:add: Add two numbers
  - echo:get_time: Get current UTC time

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
        "text": "Echo: Hello from MCP client!"
      }
    ]
  }
}
```
