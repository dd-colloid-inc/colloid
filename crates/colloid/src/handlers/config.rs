//! Auto-config endpoints for MCP clients.

use axum::{
    extract::{Path, Query},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
pub struct ConfigQuery {
    /// API key to embed in config.
    pub token: Option<String>,
    /// Gateway URL override.
    pub url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConfigResponse {
    pub client: String,
    pub config: Value,
}

/// Get configuration for a specific client.
pub async fn client_config(
    Path(client): Path<String>,
    Query(query): Query<ConfigQuery>,
) -> impl IntoResponse {
    let base_url = query
        .url
        .unwrap_or_else(|| "http://localhost:3000".to_string());
    let token = query.token.unwrap_or_else(|| "<YOUR_API_KEY>".to_string());

    let config = match client.as_str() {
        "claude-desktop" => claude_desktop_config(&base_url, &token),
        "cursor" => cursor_config(&base_url, &token),
        "vscode" => vscode_config(&base_url, &token),
        "cline" => cline_config(&base_url, &token),
        "generic" => generic_config(&base_url, &token),
        _ => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({"error": format!("Unknown client: {}", client)})),
            )
                .into_response()
        }
    };

    Json(ConfigResponse { client, config }).into_response()
}

/// List supported clients.
pub async fn list_clients() -> impl IntoResponse {
    Json(json!({
        "clients": ["claude-desktop", "cursor", "vscode", "cline", "generic"]
    }))
}

fn claude_desktop_config(base_url: &str, token: &str) -> Value {
    json!({
        "mcpServers": {
            "colloid": {
                "url": format!("{}/mcp/sse", base_url),
                "transport": "sse",
                "headers": {
                    "X-API-Key": token
                }
            }
        }
    })
}

fn cursor_config(base_url: &str, token: &str) -> Value {
    json!({
        "mcp": {
            "servers": [{
                "name": "colloid",
                "url": format!("{}/mcp", base_url),
                "apiKey": token
            }]
        }
    })
}

fn vscode_config(base_url: &str, token: &str) -> Value {
    json!({
        "mcp.servers": [{
            "name": "colloid",
            "transport": "sse",
            "url": format!("{}/mcp/sse", base_url),
            "headers": {
                "X-API-Key": token
            }
        }]
    })
}

fn cline_config(base_url: &str, token: &str) -> Value {
    json!({
        "mcpServers": {
            "colloid": {
                "url": format!("{}/mcp/sse", base_url),
                "apiKey": token
            }
        }
    })
}

fn generic_config(base_url: &str, token: &str) -> Value {
    json!({
        "name": "colloid",
        "endpoints": {
            "mcp": format!("{}/mcp", base_url),
            "sse": format!("{}/mcp/sse", base_url),
            "health": format!("{}/health", base_url)
        },
        "auth": {
            "type": "api_key",
            "header": "X-API-Key",
            "value": token
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claude_desktop_config() {
        let config = claude_desktop_config("http://localhost:3000", "test-key");
        assert!(config["mcpServers"]["colloid"]["url"]
            .as_str()
            .unwrap()
            .contains("/mcp/sse"));
    }

    #[test]
    fn test_cursor_config() {
        let config = cursor_config("http://localhost:3000", "test-key");
        assert!(config["mcp"]["servers"].is_array());
    }
}
