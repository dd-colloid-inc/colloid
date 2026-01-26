//! Process runtime for spawning MCP servers as child processes.

use std::collections::HashMap;
use std::process::Stdio;

use colloid_core::Transport;
use tokio::process::{Child, Command};

use super::stdio::StdioTransport;
use crate::{Result, ServerError};

/// Configuration for a process-based MCP server.
#[derive(Debug, Clone)]
pub struct ProcessConfig {
    pub command: String,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
}

/// Runtime for managing process-based MCP servers.
pub struct ProcessRuntime;

impl ProcessRuntime {
    pub fn new() -> Self {
        Self
    }

    /// Spawn a new MCP server process.
    pub async fn spawn(&self, config: &ProcessConfig) -> Result<(Child, Box<dyn Transport>)> {
        let mut cmd = Command::new(&config.command);
        cmd.args(&config.args)
            .envs(&config.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // Inherit stderr so we can see server errors in the console
            .stderr(Stdio::inherit());

        let mut child = cmd
            .spawn()
            .map_err(|e| ServerError::Runtime(format!("Failed to spawn process: {}", e)))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| ServerError::Runtime("Failed to get stdin".to_string()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ServerError::Runtime("Failed to get stdout".to_string()))?;

        let transport = Box::new(StdioTransport::new(stdin, stdout));
        Ok((child, transport))
    }
}

impl Default for ProcessRuntime {
    fn default() -> Self {
        Self::new()
    }
}
