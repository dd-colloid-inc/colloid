# MCP Protocol Help

Get help with MCP (Model Context Protocol) implementation details.

## Instructions

Provide information about MCP protocol concepts based on the user's question: $ARGUMENTS

Cover these MCP topics as relevant:

### Protocol Basics
- JSON-RPC 2.0 message format
- Request/Response/Notification types
- Transport mechanisms (HTTP, SSE, stdio, WebSocket)

### Core Methods
- `initialize` - Capability negotiation
- `initialized` - Notification after init
- `ping` - Keep-alive
- `tools/list` - List available tools
- `tools/call` - Execute a tool
- `resources/list` - List resources
- `resources/read` - Read resource content
- `resources/templates/list` - List resource templates
- `prompts/list` - List prompts
- `prompts/get` - Get prompt content
- `logging/setLevel` - Set logging level

### Capabilities
- Server capabilities (tools, resources, prompts, logging)
- Client capabilities (sampling, roots)
- Capability negotiation during initialize

### Message Structures
```json
// Request
{"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {...}}

// Response
{"jsonrpc": "2.0", "id": 1, "result": {...}}

// Error
{"jsonrpc": "2.0", "id": 1, "error": {"code": -32600, "message": "..."}}

// Notification
{"jsonrpc": "2.0", "method": "notifications/...", "params": {...}}
```

### Error Codes
- -32700: Parse error
- -32600: Invalid request
- -32601: Method not found
- -32602: Invalid params
- -32603: Internal error
- -32002: Server not initialized (MCP-specific)

### Gateway-Specific Patterns

#### Tool Namespacing
The gateway namespaces tools from different servers:
```
Original:  create_issue (from github server)
Namespaced: github:create_issue
```

#### Capability Aggregation
Gateway aggregates capabilities from all connected servers:
```rust
// If ANY server has tools capability, gateway advertises tools
ServerCapabilities {
    tools: if any_server_has_tools { Some(ToolsCapability::default()) } else { None },
    resources: if any_server_has_resources { Some(ResourcesCapability::default()) } else { None },
    ...
}
```

#### Session Management
Unlike typical MCP servers, the gateway maintains sessions to track:
- Client identity (from authentication)
- Connected server sessions per client
- Tool availability per session

Provide code examples in Rust when relevant to implementation.

Reference: https://modelcontextprotocol.io/specification/2025-06-18
