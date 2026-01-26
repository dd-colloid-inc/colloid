//! Stdio transport for process-based MCP servers.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use colloid_core::{CoreError, JsonRpcRequest, JsonRpcResponse, Result, Transport};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout};
use tokio::sync::Mutex;

pub struct StdioTransport {
    stdin: Arc<Mutex<ChildStdin>>,
    stdout: Arc<Mutex<BufReader<ChildStdout>>>,
    connected: AtomicBool,
}

impl StdioTransport {
    pub fn new(stdin: ChildStdin, stdout: ChildStdout) -> Self {
        Self {
            stdin: Arc::new(Mutex::new(stdin)),
            stdout: Arc::new(Mutex::new(BufReader::new(stdout))),
            connected: AtomicBool::new(true),
        }
    }
}

#[async_trait]
impl Transport for StdioTransport {
    async fn send(&self, request: &JsonRpcRequest) -> Result<()> {
        let json = serde_json::to_string(request)?;
        let mut stdin = self.stdin.lock().await;
        stdin
            .write_all(json.as_bytes())
            .await
            .map_err(CoreError::Transport)?;
        stdin.write_all(b"\n").await.map_err(CoreError::Transport)?;
        stdin.flush().await.map_err(CoreError::Transport)?;
        Ok(())
    }

    async fn receive(&self) -> Result<JsonRpcResponse> {
        let mut stdout = self.stdout.lock().await;
        // Read lines until we get a valid JSON-RPC response
        // This handles MCP servers that print startup messages before JSON
        loop {
            let mut line = String::new();
            let bytes_read = stdout
                .read_line(&mut line)
                .await
                .map_err(CoreError::Transport)?;

            // EOF - no more data
            if bytes_read == 0 {
                return Err(CoreError::Transport(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Server closed connection",
                )));
            }

            let trimmed = line.trim();

            // Skip empty lines and non-JSON lines (startup messages, etc.)
            if trimmed.is_empty() || !trimmed.starts_with('{') {
                if !trimmed.is_empty() {
                    tracing::debug!(line = %trimmed, "Skipping non-JSON line from server");
                }
                continue;
            }

            // Try to parse as JSON-RPC response
            match serde_json::from_str::<JsonRpcResponse>(trimmed) {
                Ok(response) => return Ok(response),
                Err(e) => {
                    tracing::debug!(line = %trimmed, error = %e, "Skipping non-JSON-RPC line");
                }
            }
        }
    }

    async fn close(&self) -> Result<()> {
        self.connected.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}
