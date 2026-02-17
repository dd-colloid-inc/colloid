//! Audit logging for Colloid.

use serde::Serialize;
use std::time::SystemTime;
use tokio::sync::mpsc;

/// Audit event types.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditEventType {
    ToolCall,
    Authentication,
    AuthorizationDenied,
    RateLimited,
}

/// Audit event outcome.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutcome {
    Success,
    Failure,
    Denied,
}

/// Audit event.
#[derive(Debug, Clone, Serialize)]
pub struct AuditEvent {
    pub timestamp: u64,
    pub event_type: AuditEventType,
    pub actor: String,
    pub action: String,
    pub resource: String,
    pub outcome: AuditOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

/// Audit logger.
pub struct AuditLogger {
    sender: mpsc::Sender<AuditEvent>,
}

impl AuditLogger {
    pub fn new() -> Self {
        let (sender, mut receiver) = mpsc::channel::<AuditEvent>(1024);

        // Background task to process audit events
        tokio::spawn(async move {
            while let Some(event) = receiver.recv().await {
                // In production, write to file/database/external service
                if let Ok(json) = serde_json::to_string(&event) {
                    tracing::info!(target: "audit", "{}", json);
                }
            }
        });

        Self { sender }
    }

    /// Log an audit event.
    pub fn log(&self, event: AuditEvent) {
        let _ = self.sender.try_send(event);
    }

    /// Log a tool call.
    pub fn log_tool_call(&self, actor: &str, tool: &str, outcome: AuditOutcome) {
        self.log(AuditEvent {
            timestamp: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            event_type: AuditEventType::ToolCall,
            actor: actor.to_string(),
            action: "execute".to_string(),
            resource: format!("tool:{}", tool),
            outcome,
            details: None,
        });
    }

    /// Log authorization denied.
    pub fn log_authz_denied(&self, actor: &str, tool: &str) {
        self.log(AuditEvent {
            timestamp: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            event_type: AuditEventType::AuthorizationDenied,
            actor: actor.to_string(),
            action: "execute".to_string(),
            resource: format!("tool:{}", tool),
            outcome: AuditOutcome::Denied,
            details: None,
        });
    }
}

impl Default for AuditLogger {
    fn default() -> Self {
        Self::new()
    }
}
