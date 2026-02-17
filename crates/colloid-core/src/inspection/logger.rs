//! Inspection event logging and audit trail.
//!
//! Provides structured logging for all inspection events,
//! supporting compliance and debugging requirements.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::sync::RwLock;

use super::actions::AlertSeverity;
use super::InspectionContext;
use crate::JsonRpcRequest;

/// Event types for inspection logging.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InspectionEventType {
    /// Request received
    RequestReceived,
    /// Request inspected (passed all policies)
    RequestPassed,
    /// Request blocked by policy
    RequestBlocked,
    /// Request rate limited
    RequestRateLimited,
    /// Data redacted
    DataRedacted,
    /// Alert triggered
    AlertTriggered,
    /// Response inspected
    ResponseInspected,
    /// Policy matched
    PolicyMatched,
    /// Inspection error
    Error,
}

/// A single inspection event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectionEvent {
    /// Event ID
    pub id: String,
    /// Event type
    pub event_type: InspectionEventType,
    /// Timestamp
    pub timestamp: DateTime<Utc>,
    /// Request ID
    pub request_id: String,
    /// Session ID
    pub session_id: String,
    /// User subject
    pub subject: String,
    /// User roles
    pub roles: Vec<String>,
    /// Method name
    pub method: Option<String>,
    /// Tool name (for tools/call)
    pub tool_name: Option<String>,
    /// Server ID
    pub server_id: Option<String>,
    /// Client IP
    pub client_ip: Option<String>,
    /// Policy name (if applicable)
    pub policy_name: Option<String>,
    /// Action taken
    pub action: Option<String>,
    /// Duration in microseconds
    pub duration_us: Option<u64>,
    /// Additional data
    #[serde(default)]
    pub data: HashMap<String, Value>,
    /// Error message (if any)
    pub error: Option<String>,
}

impl InspectionEvent {
    /// Create a new event from context.
    pub fn new(event_type: InspectionEventType, ctx: &InspectionContext) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            event_type,
            timestamp: Utc::now(),
            request_id: ctx.request_id.clone(),
            session_id: ctx.session_id.clone(),
            subject: ctx.subject.clone(),
            roles: ctx.roles.clone(),
            method: None,
            tool_name: ctx.tool_name.clone(),
            server_id: ctx.server_id.clone(),
            client_ip: ctx.client_ip.clone(),
            policy_name: None,
            action: None,
            duration_us: None,
            data: HashMap::new(),
            error: None,
        }
    }

    pub fn with_method(mut self, method: impl Into<String>) -> Self {
        self.method = Some(method.into());
        self
    }

    pub fn with_policy(mut self, policy_name: impl Into<String>) -> Self {
        self.policy_name = Some(policy_name.into());
        self
    }

    pub fn with_action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    pub fn with_duration(mut self, duration_us: u64) -> Self {
        self.duration_us = Some(duration_us);
        self
    }

    pub fn with_data(mut self, key: impl Into<String>, value: Value) -> Self {
        self.data.insert(key.into(), value);
        self
    }

    pub fn with_error(mut self, error: impl Into<String>) -> Self {
        self.error = Some(error.into());
        self
    }
}

/// Event handler trait for custom event processing.
#[async_trait::async_trait]
pub trait InspectionEventHandler: Send + Sync {
    /// Handle an inspection event.
    async fn handle(&self, event: &InspectionEvent);

    /// Handler name for logging.
    fn name(&self) -> &'static str;
}

/// Default tracing-based event handler.
pub struct TracingEventHandler;

#[async_trait::async_trait]
impl InspectionEventHandler for TracingEventHandler {
    async fn handle(&self, event: &InspectionEvent) {
        match event.event_type {
            InspectionEventType::RequestReceived => {
                tracing::debug!(
                    request_id = %event.request_id,
                    subject = %event.subject,
                    method = ?event.method,
                    tool = ?event.tool_name,
                    "Inspection: request received"
                );
            }
            InspectionEventType::RequestPassed => {
                tracing::info!(
                    request_id = %event.request_id,
                    subject = %event.subject,
                    method = ?event.method,
                    tool = ?event.tool_name,
                    duration_us = ?event.duration_us,
                    "Inspection: request passed"
                );
            }
            InspectionEventType::RequestBlocked => {
                tracing::warn!(
                    request_id = %event.request_id,
                    subject = %event.subject,
                    method = ?event.method,
                    tool = ?event.tool_name,
                    policy = ?event.policy_name,
                    "Inspection: request blocked"
                );
            }
            InspectionEventType::RequestRateLimited => {
                tracing::warn!(
                    request_id = %event.request_id,
                    subject = %event.subject,
                    tool = ?event.tool_name,
                    "Inspection: request rate limited"
                );
            }
            InspectionEventType::DataRedacted => {
                tracing::debug!(
                    request_id = %event.request_id,
                    subject = %event.subject,
                    "Inspection: data redacted"
                );
            }
            InspectionEventType::AlertTriggered => {
                tracing::warn!(
                    request_id = %event.request_id,
                    subject = %event.subject,
                    policy = ?event.policy_name,
                    "Inspection: alert triggered"
                );
            }
            InspectionEventType::PolicyMatched => {
                tracing::debug!(
                    request_id = %event.request_id,
                    policy = ?event.policy_name,
                    action = ?event.action,
                    "Inspection: policy matched"
                );
            }
            InspectionEventType::Error => {
                tracing::error!(
                    request_id = %event.request_id,
                    error = ?event.error,
                    "Inspection: error occurred"
                );
            }
            _ => {
                tracing::trace!(
                    request_id = %event.request_id,
                    event_type = ?event.event_type,
                    "Inspection event"
                );
            }
        }
    }

    fn name(&self) -> &'static str {
        "tracing"
    }
}

/// Inspection logger that manages event handlers and batching.
pub struct InspectionLogger {
    handlers: Vec<Arc<dyn InspectionEventHandler>>,
    event_tx: mpsc::Sender<InspectionEvent>,
    buffer: Arc<RwLock<VecDeque<InspectionEvent>>>,
}

impl InspectionLogger {
    /// Create a new inspection logger with a bounded event buffer.
    ///
    /// When the buffer is full, oldest events are dropped to make room for new ones.
    pub fn new(buffer_size: usize) -> Self {
        let (event_tx, mut event_rx) = mpsc::channel::<InspectionEvent>(1000);
        let buffer = Arc::new(RwLock::new(VecDeque::with_capacity(buffer_size)));
        let buffer_clone = buffer.clone();

        // Spawn background task to process events into bounded buffer
        tokio::spawn(async move {
            while let Some(event) = event_rx.recv().await {
                let mut buf = buffer_clone.write().await;
                if buf.len() >= buffer_size {
                    // Drop oldest events to stay within capacity
                    let overflow = buf.len() - buffer_size + 1;
                    tracing::debug!(
                        dropped = overflow,
                        "Inspection logger buffer full, dropping oldest events"
                    );
                    buf.drain(..overflow);
                }
                buf.push_back(event);
            }
        });

        Self {
            handlers: vec![Arc::new(TracingEventHandler)],
            event_tx,
            buffer,
        }
    }

    /// Add an event handler.
    pub fn add_handler<H: InspectionEventHandler + 'static>(&mut self, handler: H) {
        self.handlers.push(Arc::new(handler));
    }

    /// Log an event.
    pub async fn log(&self, event: InspectionEvent) {
        // Send to all handlers
        for handler in &self.handlers {
            handler.handle(&event).await;
        }

        // Send to buffer
        let _ = self.event_tx.send(event).await;
    }

    /// Log request received.
    pub async fn log_request_received(&self, ctx: &InspectionContext, request: &JsonRpcRequest) {
        let event = InspectionEvent::new(InspectionEventType::RequestReceived, ctx)
            .with_method(&request.method);
        self.log(event).await;
    }

    /// Log request passed.
    pub async fn log_request_passed(
        &self,
        ctx: &InspectionContext,
        method: &str,
        duration_us: u64,
    ) {
        let event = InspectionEvent::new(InspectionEventType::RequestPassed, ctx)
            .with_method(method)
            .with_duration(duration_us);
        self.log(event).await;
    }

    /// Log request blocked.
    pub async fn log_request_blocked(
        &self,
        ctx: &InspectionContext,
        policy_name: &str,
        reason: &str,
    ) {
        let event = InspectionEvent::new(InspectionEventType::RequestBlocked, ctx)
            .with_policy(policy_name)
            .with_data("reason", Value::String(reason.to_string()));
        self.log(event).await;
    }

    /// Log rate limited.
    pub async fn log_rate_limited(&self, ctx: &InspectionContext, policy_name: &str) {
        let event = InspectionEvent::new(InspectionEventType::RequestRateLimited, ctx)
            .with_policy(policy_name);
        self.log(event).await;
    }

    /// Log data redacted.
    pub async fn log_data_redacted(&self, ctx: &InspectionContext, redacted_fields: Vec<String>) {
        let event = InspectionEvent::new(InspectionEventType::DataRedacted, ctx).with_data(
            "redacted_fields",
            Value::Array(redacted_fields.into_iter().map(Value::String).collect()),
        );
        self.log(event).await;
    }

    /// Log alert triggered.
    pub async fn log_alert_triggered(
        &self,
        ctx: &InspectionContext,
        policy_name: &str,
        severity: AlertSeverity,
        message: &str,
    ) {
        let event = InspectionEvent::new(InspectionEventType::AlertTriggered, ctx)
            .with_policy(policy_name)
            .with_data(
                "severity",
                serde_json::to_value(severity).unwrap_or_default(),
            )
            .with_data("message", Value::String(message.to_string()));
        self.log(event).await;
    }

    /// Log policy matched.
    pub async fn log_policy_matched(
        &self,
        ctx: &InspectionContext,
        policy_name: &str,
        action: &str,
    ) {
        let event = InspectionEvent::new(InspectionEventType::PolicyMatched, ctx)
            .with_policy(policy_name)
            .with_action(action);
        self.log(event).await;
    }

    /// Log error.
    pub async fn log_error(&self, ctx: &InspectionContext, error: &str) {
        let event = InspectionEvent::new(InspectionEventType::Error, ctx).with_error(error);
        self.log(event).await;
    }

    /// Get recent events from buffer.
    pub async fn get_recent_events(&self) -> Vec<InspectionEvent> {
        self.buffer.read().await.iter().cloned().collect()
    }

    /// Get event count.
    pub async fn event_count(&self) -> usize {
        self.buffer.read().await.len()
    }
}

impl Default for InspectionLogger {
    fn default() -> Self {
        Self::new(1000)
    }
}

/// Audit record for compliance reporting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    /// Record ID
    pub id: String,
    /// Timestamp
    pub timestamp: DateTime<Utc>,
    /// User subject
    pub subject: String,
    /// Action performed
    pub action: String,
    /// Resource affected
    pub resource: String,
    /// Outcome (success/failure/blocked)
    pub outcome: AuditOutcome,
    /// Policy that triggered the outcome
    pub policy: Option<String>,
    /// Client IP
    pub client_ip: Option<String>,
    /// Additional details
    pub details: HashMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuditOutcome {
    Success,
    Failure,
    Blocked,
    RateLimited,
}

impl AuditRecord {
    /// Create an audit record from an inspection event.
    /// This is used for compliance reporting and audit trails.
    #[allow(dead_code)]
    pub fn from_event(event: &InspectionEvent) -> Self {
        let outcome = match event.event_type {
            InspectionEventType::RequestPassed => AuditOutcome::Success,
            InspectionEventType::RequestBlocked => AuditOutcome::Blocked,
            InspectionEventType::RequestRateLimited => AuditOutcome::RateLimited,
            InspectionEventType::Error => AuditOutcome::Failure,
            _ => AuditOutcome::Success,
        };

        Self {
            id: event.id.clone(),
            timestamp: event.timestamp,
            subject: event.subject.clone(),
            action: event
                .method
                .clone()
                .unwrap_or_else(|| "unknown".to_string()),
            resource: event
                .tool_name
                .clone()
                .unwrap_or_else(|| "gateway".to_string()),
            outcome,
            policy: event.policy_name.clone(),
            client_ip: event.client_ip.clone(),
            details: event.data.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_context() -> InspectionContext {
        InspectionContext::new(
            "req-1".to_string(),
            "user@example.com".to_string(),
            "session-1".to_string(),
        )
        .with_roles(vec!["developer".to_string()])
        .with_tool("github:create_issue".to_string())
        .with_client_ip("192.168.1.1".to_string())
    }

    #[test]
    fn test_inspection_event_creation() {
        let ctx = test_context();
        let event = InspectionEvent::new(InspectionEventType::RequestReceived, &ctx)
            .with_method("tools/call")
            .with_policy("test-policy")
            .with_duration(1000);

        assert_eq!(event.request_id, "req-1");
        assert_eq!(event.subject, "user@example.com");
        assert_eq!(event.method, Some("tools/call".to_string()));
        assert_eq!(event.policy_name, Some("test-policy".to_string()));
        assert_eq!(event.duration_us, Some(1000));
    }

    #[test]
    fn test_audit_record_from_event() {
        let ctx = test_context();
        let event = InspectionEvent::new(InspectionEventType::RequestBlocked, &ctx)
            .with_method("tools/call")
            .with_policy("block-dangerous");

        let record = AuditRecord::from_event(&event);

        assert_eq!(record.subject, "user@example.com");
        assert_eq!(record.action, "tools/call");
        assert_eq!(record.resource, "github:create_issue");
        assert!(matches!(record.outcome, AuditOutcome::Blocked));
        assert_eq!(record.policy, Some("block-dangerous".to_string()));
    }

    #[tokio::test]
    async fn test_inspection_logger() {
        let logger = InspectionLogger::new(10);
        let ctx = test_context();

        logger
            .log_request_received(&ctx, &crate::JsonRpcRequest::new(1_i64, "tools/call"))
            .await;
        logger.log_request_passed(&ctx, "tools/call", 500).await;

        // Events are processed asynchronously
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}
