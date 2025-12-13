//! Server management handlers.

use axum::{extract::State, Json};
use serde::Serialize;
use std::sync::Arc;

use crate::AppState;

#[derive(Serialize)]
pub struct ServerInfo {
    pub id: String,
    pub status: &'static str,
}

#[derive(Serialize)]
pub struct ServersResponse {
    pub servers: Vec<ServerInfo>,
}

/// List all registered MCP servers.
pub async fn list_servers(State(state): State<Arc<AppState>>) -> Json<ServersResponse> {
    let servers: Vec<ServerInfo> = state
        .servers
        .list()
        .into_iter()
        .map(|id| ServerInfo {
            id,
            status: "running",
        })
        .collect();

    Json(ServersResponse { servers })
}
