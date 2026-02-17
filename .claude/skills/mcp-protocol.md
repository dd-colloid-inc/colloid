# MCP Protocol Skill

Model Context Protocol implementation for Colloid. Use when implementing MCP methods, routing, or transport.

> Related: [MCP Spec](https://modelcontextprotocol.io/specification/2025-06-18) | [CLAUDE.md](../../CLAUDE.md)

## Quick Reference

| Component | Location | Purpose |
|-----------|----------|---------|
| JSON-RPC types | `colloid-core/src/protocol/jsonrpc.rs` | Request/Response |
| MCP messages | `colloid-core/src/protocol/mcp.rs` | Tool, Resource types |
| Tool router | `colloid-core/src/router/mod.rs` | Namespace routing |
| Session manager | `colloid-core/src/session/mod.rs` | Client sessions |
| Handlers | `colloid/src/handlers/mcp.rs` | Method handlers |

## Protocol Flow

```
Client                Gateway                 Servers
  │                      │                       │
  │── initialize ───────>│── initialize ────────>│ (per server)
  │<── capabilities ─────│<── capabilities ──────│
  │                      │                       │
  │── tools/list ───────>│── tools/list ────────>│ (all servers)
  │<── namespaced tools ─│<── tools ─────────────│
  │                      │                       │
  │── tools/call ───────>│                       │
  │   "github:create_pr" │── tools/call ────────>│ (github server)
  │<── result ───────────│<── result ────────────│
```

## Tool Namespacing

Gateway namespaces all tools as `server_id:tool_name`:

```rust
// Parse "github:create_issue" → ("github", "create_issue")
let (server_id, tool_name) = name.split_once(':')
    .ok_or(CoreError::InvalidToolName)?;
```

## MCP Methods

| Method | Purpose | Handler |
|--------|---------|---------|
| `initialize` | Start session, exchange capabilities | `handle_initialize` |
| `tools/list` | List all tools (aggregated) | `handle_tools_list` |
| `tools/call` | Execute tool (routed) | `handle_tools_call` |
| `resources/list` | List resources | `handle_resources_list` |
| `resources/read` | Read resource content | `handle_resources_read` |
| `prompts/list` | List prompts | `handle_prompts_list` |
| `prompts/get` | Get prompt messages | `handle_prompts_get` |

## JSON-RPC Error Codes

| Code | Constant | Meaning |
|------|----------|---------|
| -32700 | `PARSE_ERROR` | Invalid JSON |
| -32600 | `INVALID_REQUEST` | Invalid request |
| -32601 | `METHOD_NOT_FOUND` | Unknown method |
| -32602 | `INVALID_PARAMS` | Invalid parameters |
| -32603 | `INTERNAL_ERROR` | Server error |
| -32100 | `SESSION_NOT_FOUND` | Session expired |
| -32101 | `SERVER_NOT_FOUND` | Unknown server |
| -32103 | `AUTHORIZATION_DENIED` | Not authorized |
| -32104 | `RATE_LIMITED` | Too many requests |
| -32105 | `VALIDATION_ERROR` | Input validation failed |

## Transport

The `Transport` trait provides an atomic `request()` method for send+receive:

```rust
#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, request: &JsonRpcRequest) -> Result<()>;
    async fn receive(&self) -> Result<JsonRpcResponse>;
    async fn close(&self) -> Result<()>;
    fn is_connected(&self) -> bool;

    /// Atomic send+receive (override for shared connections).
    async fn request(&self, request: &JsonRpcRequest) -> Result<JsonRpcResponse>;
}
```

**Always use `transport.request()` instead of separate `send()`/`receive()`** to prevent interleaved messages from concurrent callers.

### HTTP POST (Stateless)
```
POST /mcp
Content-Type: application/json
X-API-Key: xxx

{"jsonrpc":"2.0","id":1,"method":"tools/list"}
```

### SSE (Streaming)
```
GET /mcp/sse
X-API-Key: xxx

event: message
data: {"jsonrpc":"2.0","id":1,"result":{...}}
```

### Unique JSON-RPC IDs

Backend requests use monotonic `AtomicI64` counters — never hardcoded IDs:

```rust
static NEXT_REQUEST_ID: AtomicI64 = AtomicI64::new(1);
let request = JsonRpcRequest::new(
    NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed),
    "tools/call",
);
```

## Workflows

`execution_order()` returns `Result` — errors on circular or missing dependencies:

```rust
// Returns Err(CoreError::WorkflowError(...)) on:
// - Circular dependency (a depends on b, b depends on a)
// - Missing dependency (step references unknown step)
let batches = execution_order(&workflow.steps)?;
```

Interpolation has a **100 iteration limit** to prevent infinite loops from recursive templates.

## Adding New Method

1. Add types in `colloid-core/src/protocol/mcp.rs`
2. Add handler in `colloid/src/handlers/mcp.rs`
3. Add routing in handler's match statement
4. Write tests

## Checklist

- [ ] Tool names follow `server:tool` format
- [ ] All methods return valid JSON-RPC responses
- [ ] Error codes match specification
- [ ] Session validated before method handling
- [ ] RBAC checked before tool execution
- [ ] Use `transport.request()` (not separate send/receive)
- [ ] Use `AtomicI64` for JSON-RPC IDs (not hardcoded)
- [ ] Handle `execution_order()` `Result` (circular/missing deps)
