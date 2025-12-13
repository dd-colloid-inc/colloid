//! Transport abstraction for MCP communication.

use async_trait::async_trait;

use crate::protocol::{JsonRpcRequest, JsonRpcResponse};
use crate::Result;

/// Transport trait for sending/receiving JSON-RPC messages.
#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, request: &JsonRpcRequest) -> Result<()>;
    async fn receive(&self) -> Result<JsonRpcResponse>;
    async fn close(&self) -> Result<()>;
    fn is_connected(&self) -> bool;
}
