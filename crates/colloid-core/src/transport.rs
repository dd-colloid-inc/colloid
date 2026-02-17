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

    /// Atomically send a request and receive the response.
    ///
    /// This default implementation calls `send` then `receive` sequentially.
    /// Transports that need atomicity (e.g., shared connections) should override
    /// this to hold a lock across both operations, preventing interleaved
    /// send/receive from concurrent callers.
    async fn request(&self, request: &JsonRpcRequest) -> Result<JsonRpcResponse> {
        self.send(request).await?;
        self.receive().await
    }
}
