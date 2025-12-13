# MCP Protocol Skill

Expert knowledge for implementing the Model Context Protocol (MCP) in Colloid.

> Related: [ARCHITECTURE.md](../../ARCHITECTURE.md) | [CLAUDE.md](../../CLAUDE.md) | [INDEX.md](../../INDEX.md)

## Protocol Overview

MCP uses JSON-RPC 2.0 for communication between:
- **Host/Client**: LLM application (Claude Desktop, custom apps)
- **Gateway**: This project - aggregates multiple servers
- **Server**: Capability provider (tools, resources, prompts)

## Message Types

### JSON-RPC 2.0 Request
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,  // Always "2.0"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestId {
    Number(i64),
    String(String),
}
```

### JSON-RPC 2.0 Response
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: Option<RequestId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}
```

### JSON-RPC Error Codes
```rust
pub mod error_codes {
    // Standard JSON-RPC errors
    pub const PARSE_ERROR: i32 = -32700;
    pub const INVALID_REQUEST: i32 = -32600;
    pub const METHOD_NOT_FOUND: i32 = -32601;
    pub const INVALID_PARAMS: i32 = -32602;
    pub const INTERNAL_ERROR: i32 = -32603;

    // MCP-specific errors
    pub const SERVER_NOT_INITIALIZED: i32 = -32002;
}
```

## Lifecycle Methods

### Initialize
```rust
// Client -> Gateway
#[derive(Debug, Serialize, Deserialize)]
pub struct InitializeParams {
    #[serde(rename = "protocolVersion")]
    pub protocol_version: String,
    pub capabilities: ClientCapabilities,
    #[serde(rename = "clientInfo")]
    pub client_info: Implementation,
}

// Gateway -> Client
#[derive(Debug, Serialize, Deserialize)]
pub struct InitializeResult {
    #[serde(rename = "protocolVersion")]
    pub protocol_version: String,
    pub capabilities: ServerCapabilities,
    #[serde(rename = "serverInfo")]
    pub server_info: Implementation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Implementation {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientCapabilities {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sampling: Option<SamplingCapability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roots: Option<RootsCapability>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServerCapabilities {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<ToolsCapability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resources: Option<ResourcesCapability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompts: Option<PromptsCapability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logging: Option<LoggingCapability>,
}
```

### Gateway Capability Aggregation
```rust
impl Gateway {
    /// Aggregate capabilities from all connected servers
    pub async fn aggregate_capabilities(&self, session: &Session) -> ServerCapabilities {
        let mut has_tools = false;
        let mut has_resources = false;
        let mut has_prompts = false;

        for server_session in session.server_sessions.iter() {
            let caps = &server_session.capabilities;
            has_tools |= caps.tools.is_some();
            has_resources |= caps.resources.is_some();
            has_prompts |= caps.prompts.is_some();
        }

        ServerCapabilities {
            tools: if has_tools { Some(ToolsCapability::default()) } else { None },
            resources: if has_resources { Some(ResourcesCapability::default()) } else { None },
            prompts: if has_prompts { Some(PromptsCapability::default()) } else { None },
            logging: Some(LoggingCapability::default()),
        }
    }
}
```

## Tools

### List Tools
```rust
// method: "tools/list"
#[derive(Debug, Serialize, Deserialize)]
pub struct ListToolsResult {
    pub tools: Vec<Tool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,  // JSON Schema
}
```

### Call Tool
```rust
// method: "tools/call"
#[derive(Debug, Serialize, Deserialize)]
pub struct CallToolParams {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CallToolResult {
    pub content: Vec<Content>,
    #[serde(rename = "isError", skip_serializing_if = "Option::is_none")]
    pub is_error: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Content {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "image")]
    Image { data: String, mime_type: String },
    #[serde(rename = "resource")]
    Resource { resource: ResourceContents },
}
```

### Gateway Tool Handling
```rust
impl Gateway {
    /// Handle tools/list - aggregate from all servers
    pub async fn handle_tools_list(&self, session: &Session) -> Result<ListToolsResult> {
        let mut all_tools = Vec::new();

        for entry in session.server_sessions.iter() {
            let server_id = entry.key();
            let server_session = entry.value();

            // Get tools from this server
            let result = server_session.list_tools().await?;

            // Namespace tools: "github:create_issue"
            for tool in result.tools {
                all_tools.push(Tool {
                    name: format!("{}:{}", server_id, tool.name),
                    description: tool.description,
                    input_schema: tool.input_schema,
                });
            }
        }

        Ok(ListToolsResult {
            tools: all_tools,
            next_cursor: None,
        })
    }

    /// Handle tools/call - route to correct server
    pub async fn handle_tools_call(
        &self,
        session: &Session,
        params: CallToolParams,
    ) -> Result<CallToolResult> {
        // Parse "github:create_issue" -> ("github", "create_issue")
        let (server_id, tool_name) = params.name
            .split_once(':')
            .ok_or_else(|| CoreError::InvalidToolName(params.name.clone()))?;

        // Get server session
        let server_session = session
            .server_sessions
            .get(server_id)
            .ok_or_else(|| CoreError::ServerNotFound(server_id.to_string()))?;

        // Forward call with original tool name
        server_session.call_tool(tool_name, params.arguments).await
    }
}
```

## Resources

### List Resources
```rust
// method: "resources/list"
#[derive(Debug, Serialize, Deserialize)]
pub struct ListResourcesResult {
    pub resources: Vec<Resource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resource {
    pub uri: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(rename = "mimeType", skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
}
```

### Read Resource
```rust
// method: "resources/read"
#[derive(Debug, Serialize, Deserialize)]
pub struct ReadResourceParams {
    pub uri: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReadResourceResult {
    pub contents: Vec<ResourceContents>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ResourceContents {
    Text {
        uri: String,
        text: String,
        #[serde(rename = "mimeType", skip_serializing_if = "Option::is_none")]
        mime_type: Option<String>,
    },
    Blob {
        uri: String,
        blob: String,  // Base64 encoded
        #[serde(rename = "mimeType", skip_serializing_if = "Option::is_none")]
        mime_type: Option<String>,
    },
}
```

### Gateway Resource Routing
```rust
pub struct ResourceRouter {
    /// URI scheme to server: "github" -> "github-server"
    scheme_map: HashMap<String, ServerId>,
    /// URI prefix to server
    prefix_map: Vec<(String, ServerId)>,
}

impl ResourceRouter {
    pub fn route(&self, uri: &str) -> Option<&ServerId> {
        // Parse URI scheme
        if let Some(scheme_end) = uri.find("://") {
            let scheme = &uri[..scheme_end];
            if let Some(server) = self.scheme_map.get(scheme) {
                return Some(server);
            }
        }

        // Check prefixes
        for (prefix, server) in &self.prefix_map {
            if uri.starts_with(prefix) {
                return Some(server);
            }
        }

        None
    }
}

impl Gateway {
    pub async fn handle_resources_read(
        &self,
        session: &Session,
        params: ReadResourceParams,
    ) -> Result<ReadResourceResult> {
        let server_id = self.resource_router
            .route(&params.uri)
            .ok_or_else(|| CoreError::NoServerForResource(params.uri.clone()))?;

        let server_session = session
            .server_sessions
            .get(server_id)
            .ok_or_else(|| CoreError::ServerNotFound(server_id.to_string()))?;

        server_session.read_resource(&params.uri).await
    }
}
```

## Prompts

### List Prompts
```rust
// method: "prompts/list"
#[derive(Debug, Serialize, Deserialize)]
pub struct ListPromptsResult {
    pub prompts: Vec<Prompt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prompt {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Vec<PromptArgument>>,
}
```

### Get Prompt
```rust
// method: "prompts/get"
#[derive(Debug, Serialize, Deserialize)]
pub struct GetPromptParams {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<HashMap<String, String>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GetPromptResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub messages: Vec<PromptMessage>,
}
```

## Transport Implementations

### HTTP Transport (for remote servers)
```rust
pub struct HttpTransport {
    client: reqwest::Client,
    url: String,
    headers: HeaderMap,
}

#[async_trait]
impl Transport for HttpTransport {
    async fn send(&self, message: &JsonRpcMessage) -> Result<()> {
        self.client
            .post(&self.url)
            .headers(self.headers.clone())
            .json(message)
            .send()
            .await?;
        Ok(())
    }

    async fn receive(&self) -> Result<JsonRpcMessage> {
        // For HTTP, response comes in same request
        // This is used with SSE for server-initiated messages
        todo!("Implement SSE receive")
    }
}
```

### Stdio Transport (for local process servers)
```rust
pub struct StdioTransport {
    stdin: Arc<Mutex<ChildStdin>>,
    stdout: Arc<Mutex<BufReader<ChildStdout>>>,
    process: Arc<Mutex<Child>>,
}

#[async_trait]
impl Transport for StdioTransport {
    async fn send(&self, message: &JsonRpcMessage) -> Result<()> {
        let json = serde_json::to_string(message)?;
        let mut stdin = self.stdin.lock().await;
        stdin.write_all(json.as_bytes()).await?;
        stdin.write_all(b"\n").await?;
        stdin.flush().await?;
        Ok(())
    }

    async fn receive(&self) -> Result<JsonRpcMessage> {
        let mut stdout = self.stdout.lock().await;
        let mut line = String::new();
        stdout.read_line(&mut line).await?;
        Ok(serde_json::from_str(&line)?)
    }

    async fn close(&self) -> Result<()> {
        let mut process = self.process.lock().await;
        process.kill().await?;
        Ok(())
    }
}
```

## Session Lifecycle

```
┌────────────────────────────────────────────────────────────────┐
│                    Gateway Session Flow                         │
│                                                                 │
│  Client                    Gateway                    Servers   │
│    │                          │                          │      │
│    │──── initialize ─────────▶│                          │      │
│    │                          │──── initialize ─────────▶│ (x N)│
│    │                          │◀─── capabilities ────────│      │
│    │◀─── aggregated caps ─────│                          │      │
│    │                          │                          │      │
│    │──── tools/list ─────────▶│                          │      │
│    │                          │──── tools/list ─────────▶│ (x N)│
│    │◀─── namespaced tools ────│◀─── tools ──────────────│      │
│    │                          │                          │      │
│    │──── tools/call ─────────▶│                          │      │
│    │     "github:create_pr"   │                          │      │
│    │                          │──── tools/call ─────────▶│      │
│    │                          │     "create_pr" (github) │      │
│    │◀─── result ──────────────│◀─── result ─────────────│      │
│                                                                 │
└────────────────────────────────────────────────────────────────┘
```

## Method Router

```rust
impl Gateway {
    pub async fn handle_message(
        &self,
        session: &Session,
        request: JsonRpcRequest,
    ) -> Result<JsonRpcResponse> {
        let result = match request.method.as_str() {
            // Lifecycle
            "initialize" => {
                let params: InitializeParams = serde_json::from_value(
                    request.params.unwrap_or_default()
                )?;
                let result = self.handle_initialize(session, params).await?;
                serde_json::to_value(result)?
            }

            // Tools
            "tools/list" => {
                let result = self.handle_tools_list(session).await?;
                serde_json::to_value(result)?
            }
            "tools/call" => {
                let params: CallToolParams = serde_json::from_value(
                    request.params.ok_or(CoreError::MissingParams)?
                )?;
                let result = self.handle_tools_call(session, params).await?;
                serde_json::to_value(result)?
            }

            // Resources
            "resources/list" => {
                let result = self.handle_resources_list(session).await?;
                serde_json::to_value(result)?
            }
            "resources/read" => {
                let params: ReadResourceParams = serde_json::from_value(
                    request.params.ok_or(CoreError::MissingParams)?
                )?;
                let result = self.handle_resources_read(session, params).await?;
                serde_json::to_value(result)?
            }

            // Prompts
            "prompts/list" => {
                let result = self.handle_prompts_list(session).await?;
                serde_json::to_value(result)?
            }
            "prompts/get" => {
                let params: GetPromptParams = serde_json::from_value(
                    request.params.ok_or(CoreError::MissingParams)?
                )?;
                let result = self.handle_prompts_get(session, params).await?;
                serde_json::to_value(result)?
            }

            _ => {
                return Err(CoreError::MethodNotFound(request.method));
            }
        };

        Ok(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: request.id,
            result: Some(result),
            error: None,
        })
    }
}
```

## Reference

- [MCP Specification (2025-06-18)](https://modelcontextprotocol.io/specification/2025-06-18)
- [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
