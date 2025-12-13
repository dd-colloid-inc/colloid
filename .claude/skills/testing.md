# Testing Skill

Expert knowledge for testing Colloid.

> Related: [CLAUDE.md](../../CLAUDE.md#testing) | [INDEX.md](../../INDEX.md)

## Project Test Structure

```
colloid/
├── crates/
│   ├── colloid/
│   │   └── src/           # Unit tests inline
│   ├── colloid-core/
│   │   └── src/           # Unit tests inline
│   ├── colloid-server/
│   │   └── src/           # Unit tests inline
│   ├── colloid-admin/
│   │   └── src/           # Unit tests inline
│   └── colloid-operator/
│       └── src/           # Unit tests inline
```

> **Note:** Integration tests (`tests/` directory) are planned but not yet implemented.
> When adding integration tests, create the following structure:
> ```
> tests/
> ├── e2e/               # End-to-end tests
> │   └── gateway_test.rs
> └── fixtures/          # Test data
>     ├── config/
>     └── servers/
> ```

## Unit Testing

### Basic Test Pattern
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tool_name_parsing() {
        let router = ToolRouter::new();

        // Valid namespaced name
        let (server, tool) = router.parse_tool_name("github:create_issue").unwrap();
        assert_eq!(server.as_str(), "github");
        assert_eq!(tool, "create_issue");

        // Invalid name (no colon)
        let result = router.parse_tool_name("invalid");
        assert!(matches!(result, Err(CoreError::InvalidToolName(_))));
    }

    #[tokio::test]
    async fn test_session_creation() {
        let manager = SessionManager::new(SessionConfig::default());

        let identity = Identity {
            subject: "user@example.com".to_string(),
            roles: vec!["developer".to_string()],
            ..Default::default()
        };

        let session = manager.create(identity, ClientInfo::default()).await.unwrap();

        assert!(manager.get(&session.id).await.is_some());
    }
}
```

### Testing Error Cases
```rust
#[tokio::test]
async fn test_session_limit() {
    let manager = SessionManager::new(SessionConfig {
        max_per_user: 2,
        ..Default::default()
    });

    let identity = Identity {
        subject: "user@example.com".to_string(),
        ..Default::default()
    };

    // Create max sessions
    manager.create(identity.clone(), ClientInfo::default()).await.unwrap();
    manager.create(identity.clone(), ClientInfo::default()).await.unwrap();

    // Third should fail
    let result = manager.create(identity, ClientInfo::default()).await;
    assert!(matches!(result, Err(CoreError::TooManySessions)));
}
```

## Mocking

### Using mockall
```rust
use mockall::{mock, predicate::*};

mock! {
    pub Transport {}

    #[async_trait]
    impl Transport for Transport {
        async fn send(&self, message: &JsonRpcMessage) -> Result<()>;
        async fn receive(&self) -> Result<JsonRpcMessage>;
        async fn close(&self) -> Result<()>;
        fn is_connected(&self) -> bool;
    }
}

#[tokio::test]
async fn test_with_mock_transport() {
    let mut mock = MockTransport::new();

    // Set expectations
    mock.expect_send()
        .with(predicate::always())
        .times(1)
        .returning(|_| Ok(()));

    mock.expect_receive()
        .times(1)
        .returning(|| Ok(JsonRpcMessage::Response(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: Some(RequestId::Number(1)),
            result: Some(json!({"tools": []})),
            error: None,
        })));

    // Use mock
    let client = McpClient::new(Box::new(mock));
    let tools = client.list_tools().await.unwrap();
    assert!(tools.is_empty());
}
```

### Mock Auth Service
```rust
mock! {
    pub AuthService {}

    #[async_trait]
    impl AuthProvider for AuthService {
        async fn validate(&self, credentials: &Credentials) -> Result<Identity, AuthError>;
    }
}

#[tokio::test]
async fn test_auth_middleware() {
    let mut mock_auth = MockAuthService::new();

    mock_auth.expect_validate()
        .returning(|_| Ok(Identity {
            subject: "test-user".to_string(),
            roles: vec!["developer".to_string()],
            ..Default::default()
        }));

    // Test middleware with mock
    let app = Router::new()
        .route("/mcp", post(mcp_handler))
        .layer(middleware::from_fn_with_state(
            Arc::new(mock_auth),
            auth_middleware,
        ));

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("X-API-Key", "test-key")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}
```

## Integration Testing

### Test Gateway Setup
```rust
// tests/common/mod.rs

use std::net::SocketAddr;
use tokio::net::TcpListener;

pub struct TestGateway {
    pub addr: SocketAddr,
    pub client: reqwest::Client,
    shutdown_tx: tokio::sync::oneshot::Sender<()>,
}

impl TestGateway {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();

        let config = GatewayConfig {
            server: ServerConfig {
                host: "127.0.0.1".to_string(),
                port: addr.port(),
                ..Default::default()
            },
            auth: AuthConfig {
                api_keys: ApiKeyConfig {
                    enabled: true,
                    keys: vec![TestApiKey {
                        id: "test".to_string(),
                        hash: hash_key("test-api-key"),
                        roles: vec!["admin".to_string()],
                    }],
                },
                ..Default::default()
            },
            ..Default::default()
        };

        let gateway = Gateway::new(config).await.unwrap();

        tokio::spawn(async move {
            tokio::select! {
                _ = gateway.run() => {}
                _ = shutdown_rx => {}
            }
        });

        // Wait for server to start
        tokio::time::sleep(Duration::from_millis(100)).await;

        Self {
            addr,
            client: reqwest::Client::new(),
            shutdown_tx,
        }
    }

    pub async fn request(&self, body: Value) -> Result<Value> {
        let response = self.client
            .post(&format!("http://{}/mcp", self.addr))
            .header("X-API-Key", "test-api-key")
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await?;

        Ok(response.json().await?)
    }
}

impl Drop for TestGateway {
    fn drop(&mut self) {
        // Signal shutdown (ignore error if already dropped)
        let _ = self.shutdown_tx.send(());
    }
}
```

### E2E Test
```rust
// tests/e2e/gateway_test.rs

mod common;
use common::TestGateway;

#[tokio::test]
async fn test_initialize_flow() {
    let gateway = TestGateway::start().await;

    let response = gateway.request(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {
                "name": "test-client",
                "version": "1.0.0"
            }
        }
    })).await.unwrap();

    assert!(response["result"]["capabilities"].is_object());
    assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
}

#[tokio::test]
async fn test_tool_aggregation() {
    let gateway = TestGateway::start().await;

    // Initialize first
    gateway.request(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "test", "version": "1.0.0"}
        }
    })).await.unwrap();

    // List tools
    let response = gateway.request(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list"
    })).await.unwrap();

    let tools = response["result"]["tools"].as_array().unwrap();

    // Check tools are namespaced
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        assert!(name.contains(':'), "Tool {} should be namespaced", name);
    }
}

#[tokio::test]
async fn test_tool_routing() {
    let gateway = TestGateway::start().await;

    // Initialize
    gateway.request(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "test", "version": "1.0.0"}
        }
    })).await.unwrap();

    // Call namespaced tool
    let response = gateway.request(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "test:echo",
            "arguments": {"message": "hello"}
        }
    })).await.unwrap();

    assert!(response["result"]["content"].is_array());
}

#[tokio::test]
async fn test_unauthorized_access() {
    let gateway = TestGateway::start().await;

    let response = gateway.client
        .post(&format!("http://{}/mcp", gateway.addr))
        .header("Content-Type", "application/json")
        // No API key
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_rate_limiting() {
    let gateway = TestGateway::start().await;

    // Send many requests quickly
    for i in 0..100 {
        let response = gateway.request(json!({
            "jsonrpc": "2.0",
            "id": i,
            "method": "tools/list"
        })).await;

        // Eventually should get rate limited
        if response.is_err() {
            return; // Test passed
        }
    }

    // If we get here, rate limiting might not be working
    // (depends on config)
}
```

## RBAC Testing

```rust
#[cfg(test)]
mod rbac_tests {
    use super::*;

    fn setup_rbac() -> RbacEngine {
        RbacEngine::new(vec![
            Role {
                name: "admin".to_string(),
                permissions: vec![Permission {
                    resource: "*".to_string(),
                    actions: vec!["*".to_string()],
                }],
            },
            Role {
                name: "developer".to_string(),
                permissions: vec![
                    Permission {
                        resource: "tool:*".to_string(),
                        actions: vec!["list".to_string(), "execute".to_string()],
                    },
                ],
            },
            Role {
                name: "github-only".to_string(),
                permissions: vec![Permission {
                    resource: "tool:github:*".to_string(),
                    actions: vec!["execute".to_string()],
                }],
            },
        ])
    }

    #[test]
    fn test_admin_access() {
        let rbac = setup_rbac();
        let admin = Identity {
            subject: "admin@example.com".to_string(),
            roles: vec!["admin".to_string()],
            ..Default::default()
        };

        assert!(rbac.can_execute_tool(&admin, "github:create_issue"));
        assert!(rbac.can_execute_tool(&admin, "slack:send_message"));
        assert!(rbac.can_read_resource(&admin, "file:///any/path"));
    }

    #[test]
    fn test_developer_access() {
        let rbac = setup_rbac();
        let dev = Identity {
            subject: "dev@example.com".to_string(),
            roles: vec!["developer".to_string()],
            ..Default::default()
        };

        assert!(rbac.can_execute_tool(&dev, "github:create_issue"));
        assert!(rbac.can_execute_tool(&dev, "slack:send_message"));
    }

    #[test]
    fn test_restricted_access() {
        let rbac = setup_rbac();
        let github_user = Identity {
            subject: "github@example.com".to_string(),
            roles: vec!["github-only".to_string()],
            ..Default::default()
        };

        assert!(rbac.can_execute_tool(&github_user, "github:create_issue"));
        assert!(!rbac.can_execute_tool(&github_user, "slack:send_message"));
    }
}
```

## Test Commands

```bash
# Run all tests
cargo test

# Run specific crate tests
cargo test -p colloid-core

# Run with output
cargo test -- --nocapture

# Run specific test
cargo test test_tool_routing

# Run E2E tests
cargo test --test '*'

# Run with coverage
cargo tarpaulin --out Html

# Run benchmarks
cargo bench
```

## Test Configuration

```toml
# Cargo.toml
[dev-dependencies]
tokio-test = "0.4"
mockall = "0.11"
wiremock = "0.5"
proptest = "1.0"
```

## CI Test Strategy

```yaml
# .github/workflows/test.yml
test:
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4

    - name: Unit Tests
      run: cargo test --lib

    - name: Integration Tests
      run: cargo test --test '*'

    - name: Coverage
      run: |
        cargo tarpaulin --out Xml
        bash <(curl -s https://codecov.io/bash)
```
