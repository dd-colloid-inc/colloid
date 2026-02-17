//! Inspection actions that execute when policies match.
//!
//! Actions can:
//! - Block requests
//! - Redact sensitive data
//! - Rate limit users
//! - Send alerts
//! - Log events
//! - Transform requests/responses

use crate::protocol::error_codes;
use crate::{JsonRpcError, JsonRpcRequest, JsonRpcResponse};
use dashmap::DashMap;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::InspectionContext;

/// Result of executing an inspection action.
#[derive(Debug, Clone)]
pub enum ActionResult {
    /// Continue processing
    Continue,
    /// Request was modified
    Modified,
    /// Block the request
    Block(JsonRpcError),
    /// Alert was triggered
    Alert(AlertInfo),
}

/// Information about a triggered alert.
#[derive(Debug, Clone, Serialize)]
pub struct AlertInfo {
    pub policy_name: String,
    pub severity: AlertSeverity,
    pub message: String,
    pub context: HashMap<String, String>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// Alert severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlertSeverity {
    Low,
    #[default]
    Medium,
    High,
    Critical,
}

/// Inspection action types.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InspectionAction {
    /// Block the request
    Block(BlockAction),
    /// Redact sensitive data
    Redact(RedactAction),
    /// Apply rate limiting
    RateLimit(RateLimitAction),
    /// Send an alert
    Alert(AlertAction),
    /// Log the event
    Log(LogAction),
    /// Transform request/response
    Transform(TransformAction),
}

/// Block action configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockAction {
    /// Error code to return
    #[serde(default = "default_error_code")]
    pub error_code: i32,
    /// Error message
    #[serde(default = "default_block_message")]
    pub message: String,
    /// Additional data to include in error
    #[serde(default)]
    pub data: Option<Value>,
}

fn default_error_code() -> i32 {
    error_codes::AUTHORIZATION_DENIED
}

fn default_block_message() -> String {
    "Request blocked by policy".to_string()
}

impl Default for BlockAction {
    fn default() -> Self {
        Self {
            error_code: default_error_code(),
            message: default_block_message(),
            data: None,
        }
    }
}

impl BlockAction {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    pub fn with_code(mut self, code: i32) -> Self {
        self.error_code = code;
        self
    }

    /// Execute the block action.
    pub fn execute(&self, _ctx: &InspectionContext, policy_name: &str) -> ActionResult {
        tracing::warn!(
            policy = %policy_name,
            error_code = %self.error_code,
            "Request blocked by inspection policy"
        );

        ActionResult::Block(JsonRpcError {
            code: self.error_code,
            message: self.message.clone(),
            data: self.data.clone(),
        })
    }
}

/// Redaction action configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactAction {
    /// Fields to always redact (JSON paths)
    #[serde(default)]
    pub fields: Vec<String>,
    /// Patterns to redact (regex)
    #[serde(default)]
    pub patterns: Vec<String>,
    /// Keys that indicate sensitive data
    #[serde(default = "default_sensitive_keys")]
    pub sensitive_keys: Vec<String>,
    /// Replacement string
    #[serde(default = "default_redaction_string")]
    pub replacement: String,
    /// Whether to redact in request
    #[serde(default = "default_true")]
    pub redact_request: bool,
    /// Whether to redact in response
    #[serde(default = "default_true")]
    pub redact_response: bool,
    /// Pre-compiled regex patterns (populated on first use)
    #[serde(skip)]
    compiled_patterns: Vec<Regex>,
    /// Pre-lowercased sensitive keys for fast comparison
    #[serde(skip)]
    lowered_sensitive_keys: Vec<String>,
}

fn default_sensitive_keys() -> Vec<String> {
    vec![
        "password".to_string(),
        "secret".to_string(),
        "token".to_string(),
        "api_key".to_string(),
        "apiKey".to_string(),
        "authorization".to_string(),
        "credentials".to_string(),
        "private_key".to_string(),
        "privateKey".to_string(),
        "access_token".to_string(),
        "accessToken".to_string(),
        "refresh_token".to_string(),
        "refreshToken".to_string(),
    ]
}

fn default_redaction_string() -> String {
    "[REDACTED]".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for RedactAction {
    fn default() -> Self {
        let sensitive_keys = default_sensitive_keys();
        let lowered_sensitive_keys = sensitive_keys.iter().map(|k| k.to_lowercase()).collect();
        Self {
            fields: Vec::new(),
            patterns: Vec::new(),
            sensitive_keys,
            replacement: default_redaction_string(),
            redact_request: true,
            redact_response: true,
            compiled_patterns: Vec::new(),
            lowered_sensitive_keys,
        }
    }
}

impl RedactAction {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.fields.push(field.into());
        self
    }

    pub fn with_pattern(mut self, pattern: impl Into<String>) -> Self {
        let pat = pattern.into();
        if let Ok(re) = Regex::new(&pat) {
            self.compiled_patterns.push(re);
        }
        self.patterns.push(pat);
        self
    }

    pub fn with_sensitive_key(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        self.lowered_sensitive_keys.push(key.to_lowercase());
        self.sensitive_keys.push(key);
        self
    }

    /// Ensure compiled state is populated (call after deserialization).
    pub fn ensure_compiled(&mut self) {
        if self.compiled_patterns.is_empty() && !self.patterns.is_empty() {
            self.compiled_patterns = self
                .patterns
                .iter()
                .filter_map(|p| Regex::new(p).ok())
                .collect();
        }
        if self.lowered_sensitive_keys.is_empty() && !self.sensitive_keys.is_empty() {
            self.lowered_sensitive_keys = self
                .sensitive_keys
                .iter()
                .map(|k| k.to_lowercase())
                .collect();
        }
    }

    /// Execute redaction on a request.
    pub fn execute_request(
        &self,
        _ctx: &InspectionContext,
        request: &mut JsonRpcRequest,
    ) -> ActionResult {
        if !self.redact_request {
            return ActionResult::Continue;
        }

        if let Some(params) = request.params.take() {
            let redacted = self.redact_value(params);
            request.params = Some(redacted);
            return ActionResult::Modified;
        }

        ActionResult::Continue
    }

    /// Execute redaction on a response.
    pub fn execute_response(
        &self,
        _ctx: &InspectionContext,
        response: &mut JsonRpcResponse,
    ) -> ActionResult {
        if !self.redact_response {
            return ActionResult::Continue;
        }

        if let Some(ref mut result) = response.result {
            *result = self.redact_value(result.clone());
            return ActionResult::Modified;
        }

        ActionResult::Continue
    }

    fn redact_value(&self, value: Value) -> Value {
        match value {
            Value::String(s) => {
                let mut redacted = s;
                // Use pre-compiled patterns if available, fall back to raw patterns
                if !self.compiled_patterns.is_empty() {
                    for regex in &self.compiled_patterns {
                        redacted = regex.replace_all(&redacted, &self.replacement).to_string();
                    }
                } else {
                    for pattern in &self.patterns {
                        if let Ok(regex) = Regex::new(pattern) {
                            redacted = regex.replace_all(&redacted, &self.replacement).to_string();
                        }
                    }
                }
                Value::String(redacted)
            }
            Value::Object(map) => {
                let redacted_map: serde_json::Map<String, Value> = map
                    .into_iter()
                    .map(|(k, v)| {
                        let is_sensitive =
                            self.is_sensitive_key(&k) || self.fields.iter().any(|f| f == &k);

                        let redacted_v = if is_sensitive {
                            Value::String(self.replacement.clone())
                        } else {
                            self.redact_value(v)
                        };
                        (k, redacted_v)
                    })
                    .collect();
                Value::Object(redacted_map)
            }
            Value::Array(arr) => {
                Value::Array(arr.into_iter().map(|v| self.redact_value(v)).collect())
            }
            other => other,
        }
    }

    fn is_sensitive_key(&self, key: &str) -> bool {
        let key_lower = key.to_lowercase();
        // Use pre-lowered keys if available, fall back to runtime lowering
        if !self.lowered_sensitive_keys.is_empty() {
            self.lowered_sensitive_keys
                .iter()
                .any(|k| key_lower.contains(k.as_str()))
        } else {
            self.sensitive_keys
                .iter()
                .any(|k| key_lower.contains(&k.to_lowercase()))
        }
    }
}

/// Rate limit action configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitAction {
    /// Maximum requests per window
    pub max_requests: u32,
    /// Time window duration
    #[serde(with = "humantime_serde")]
    pub window: Duration,
    /// Rate limit key type
    #[serde(default)]
    pub key_type: RateLimitKeyType,
    /// Error message when rate limited
    #[serde(default = "default_rate_limit_message")]
    pub message: String,
}

fn default_rate_limit_message() -> String {
    "Rate limit exceeded".to_string()
}

/// How to key rate limits.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RateLimitKeyType {
    /// Per user (subject)
    #[default]
    User,
    /// Per session
    Session,
    /// Per tool
    Tool,
    /// Per user+tool combination
    UserTool,
    /// Global (all requests)
    Global,
}

impl RateLimitAction {
    pub fn new(max_requests: u32, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            key_type: RateLimitKeyType::default(),
            message: default_rate_limit_message(),
        }
    }

    pub fn with_key_type(mut self, key_type: RateLimitKeyType) -> Self {
        self.key_type = key_type;
        self
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    /// Get the rate limit key for this context.
    pub fn get_key(&self, ctx: &InspectionContext) -> String {
        match self.key_type {
            RateLimitKeyType::User => ctx.subject.clone(),
            RateLimitKeyType::Session => ctx.session_id.clone(),
            RateLimitKeyType::Tool => ctx
                .tool_name
                .clone()
                .unwrap_or_else(|| "unknown".to_string()),
            RateLimitKeyType::UserTool => {
                format!(
                    "{}:{}",
                    ctx.subject,
                    ctx.tool_name.as_deref().unwrap_or("unknown")
                )
            }
            RateLimitKeyType::Global => "global".to_string(),
        }
    }
}

/// Rate limiter state.
///
/// Uses DashMap with per-bucket Mutex for fine-grained locking.
/// Each user/key gets its own lock, eliminating contention between unrelated keys.
pub struct RateLimiter {
    buckets: DashMap<String, Mutex<TokenBucket>>,
    config: RateLimitAction,
}

struct TokenBucket {
    tokens: f64,
    last_update: Instant,
    max_tokens: f64,
    refill_rate: f64, // tokens per second
}

impl RateLimiter {
    pub fn new(config: RateLimitAction) -> Self {
        Self {
            buckets: DashMap::new(),
            config,
        }
    }

    /// Check if request should be allowed.
    pub async fn check(&self, ctx: &InspectionContext) -> ActionResult {
        let key = self.config.get_key(ctx);

        let entry = self.buckets.entry(key).or_insert_with(|| {
            Mutex::new(TokenBucket {
                tokens: self.config.max_requests as f64,
                last_update: Instant::now(),
                max_tokens: self.config.max_requests as f64,
                refill_rate: self.config.max_requests as f64 / self.config.window.as_secs_f64(),
            })
        });

        let mut bucket = entry.value().lock().unwrap_or_else(|p| p.into_inner());

        // Refill tokens
        let now = Instant::now();
        let elapsed = now.duration_since(bucket.last_update);
        bucket.tokens =
            (bucket.tokens + elapsed.as_secs_f64() * bucket.refill_rate).min(bucket.max_tokens);
        bucket.last_update = now;

        // Try to consume a token
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            ActionResult::Continue
        } else {
            tracing::warn!(
                subject = %ctx.subject,
                "Rate limit exceeded"
            );
            ActionResult::Block(JsonRpcError::new(
                error_codes::RATE_LIMITED,
                &self.config.message,
            ))
        }
    }
}

/// Alert action configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertAction {
    /// Alert severity
    #[serde(default)]
    pub severity: AlertSeverity,
    /// Alert message template
    pub message: String,
    /// Webhook URL to send alert
    #[serde(default)]
    pub webhook_url: Option<String>,
    /// Additional context to include
    #[serde(default)]
    pub include_context: Vec<String>,
    /// Whether to also log the alert
    #[serde(default = "default_true")]
    pub log_alert: bool,
}

impl AlertAction {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            severity: AlertSeverity::default(),
            message: message.into(),
            webhook_url: None,
            include_context: Vec::new(),
            log_alert: true,
        }
    }

    pub fn with_severity(mut self, severity: AlertSeverity) -> Self {
        self.severity = severity;
        self
    }

    pub fn with_webhook(mut self, url: impl Into<String>) -> Self {
        self.webhook_url = Some(url.into());
        self
    }

    /// Execute the alert action.
    pub async fn execute(&self, ctx: &InspectionContext, policy_name: &str) -> ActionResult {
        let mut context = HashMap::new();
        context.insert("subject".to_string(), ctx.subject.clone());
        context.insert("session_id".to_string(), ctx.session_id.clone());

        if let Some(ref tool) = ctx.tool_name {
            context.insert("tool".to_string(), tool.clone());
        }
        if let Some(ref server) = ctx.server_id {
            context.insert("server".to_string(), server.clone());
        }
        if let Some(ref ip) = ctx.client_ip {
            context.insert("client_ip".to_string(), ip.clone());
        }

        // Add custom context fields
        for key in &self.include_context {
            if let Some(value) = ctx.metadata.get(key) {
                context.insert(key.clone(), value.clone());
            }
        }

        let alert_info = AlertInfo {
            policy_name: policy_name.to_string(),
            severity: self.severity,
            message: self.render_message(ctx),
            context,
            timestamp: chrono::Utc::now(),
        };

        // Log the alert
        if self.log_alert {
            match self.severity {
                AlertSeverity::Low => tracing::info!(
                    policy = %policy_name,
                    severity = "low",
                    message = %alert_info.message,
                    "Inspection alert triggered"
                ),
                AlertSeverity::Medium => tracing::warn!(
                    policy = %policy_name,
                    severity = "medium",
                    message = %alert_info.message,
                    "Inspection alert triggered"
                ),
                AlertSeverity::High | AlertSeverity::Critical => tracing::error!(
                    policy = %policy_name,
                    severity = ?self.severity,
                    message = %alert_info.message,
                    "Inspection alert triggered"
                ),
            }
        }

        // Send webhook if configured
        #[cfg(feature = "webhooks")]
        if let Some(ref url) = self.webhook_url {
            // Fire and forget - don't block the request
            let url = url.clone();
            let alert = alert_info.clone();
            tokio::spawn(async move {
                if let Err(e) = Self::send_webhook(&url, &alert).await {
                    tracing::error!(error = %e, "Failed to send alert webhook");
                }
            });
        }

        #[cfg(not(feature = "webhooks"))]
        if self.webhook_url.is_some() {
            tracing::warn!("Webhook configured but 'webhooks' feature is not enabled");
        }

        ActionResult::Alert(alert_info)
    }

    fn render_message(&self, ctx: &InspectionContext) -> String {
        let mut message = self.message.clone();
        message = message.replace("{{subject}}", &ctx.subject);
        message = message.replace("{{session_id}}", &ctx.session_id);
        message = message.replace("{{tool}}", ctx.tool_name.as_deref().unwrap_or("N/A"));
        message = message.replace("{{server}}", ctx.server_id.as_deref().unwrap_or("N/A"));
        message = message.replace("{{client_ip}}", ctx.client_ip.as_deref().unwrap_or("N/A"));
        message
    }

    #[cfg(feature = "webhooks")]
    async fn send_webhook(
        url: &str,
        alert: &AlertInfo,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Simple webhook implementation
        // In production, use a proper HTTP client with retries
        let client = reqwest::Client::new();
        client
            .post(url)
            .json(alert)
            .timeout(Duration::from_secs(10))
            .send()
            .await?;
        Ok(())
    }
}

/// Log action configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogAction {
    /// Log level
    #[serde(default)]
    pub level: LogLevel,
    /// Log message template
    #[serde(default = "default_log_message")]
    pub message: String,
    /// Fields to include in log
    #[serde(default)]
    pub include_fields: Vec<String>,
    /// Whether to log full request
    #[serde(default)]
    pub log_request: bool,
    /// Whether to log full response
    #[serde(default)]
    pub log_response: bool,
}

fn default_log_message() -> String {
    "MCP call inspected".to_string()
}

/// Log levels.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    #[default]
    Info,
    Warn,
    Error,
}

impl Default for LogAction {
    fn default() -> Self {
        Self {
            level: LogLevel::Info,
            message: default_log_message(),
            include_fields: Vec::new(),
            log_request: false,
            log_response: false,
        }
    }
}

impl LogAction {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_level(mut self, level: LogLevel) -> Self {
        self.level = level;
        self
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    pub fn with_request_logging(mut self) -> Self {
        self.log_request = true;
        self
    }

    pub fn with_response_logging(mut self) -> Self {
        self.log_response = true;
        self
    }

    /// Execute the log action.
    pub fn execute(
        &self,
        ctx: &InspectionContext,
        policy_name: &str,
        request: Option<&JsonRpcRequest>,
        response: Option<&JsonRpcResponse>,
    ) -> ActionResult {
        let request_str = if self.log_request {
            request.map(|r| serde_json::to_string(r).unwrap_or_default())
        } else {
            None
        };

        let response_str = if self.log_response {
            response.map(|r| serde_json::to_string(r).unwrap_or_default())
        } else {
            None
        };

        match self.level {
            LogLevel::Trace => tracing::trace!(
                policy = %policy_name,
                subject = %ctx.subject,
                session_id = %ctx.session_id,
                tool = ?ctx.tool_name,
                server = ?ctx.server_id,
                request = ?request_str,
                response = ?response_str,
                "{}", self.message
            ),
            LogLevel::Debug => tracing::debug!(
                policy = %policy_name,
                subject = %ctx.subject,
                session_id = %ctx.session_id,
                tool = ?ctx.tool_name,
                server = ?ctx.server_id,
                request = ?request_str,
                response = ?response_str,
                "{}", self.message
            ),
            LogLevel::Info => tracing::info!(
                policy = %policy_name,
                subject = %ctx.subject,
                session_id = %ctx.session_id,
                tool = ?ctx.tool_name,
                server = ?ctx.server_id,
                "{}", self.message
            ),
            LogLevel::Warn => tracing::warn!(
                policy = %policy_name,
                subject = %ctx.subject,
                session_id = %ctx.session_id,
                tool = ?ctx.tool_name,
                server = ?ctx.server_id,
                "{}", self.message
            ),
            LogLevel::Error => tracing::error!(
                policy = %policy_name,
                subject = %ctx.subject,
                session_id = %ctx.session_id,
                tool = ?ctx.tool_name,
                server = ?ctx.server_id,
                "{}", self.message
            ),
        }

        ActionResult::Continue
    }
}

/// Transform action for modifying requests/responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformAction {
    /// Fields to add/overwrite
    #[serde(default)]
    pub set_fields: HashMap<String, Value>,
    /// Fields to remove
    #[serde(default)]
    pub remove_fields: Vec<String>,
    /// Whether to transform request
    #[serde(default = "default_true")]
    pub transform_request: bool,
    /// Whether to transform response
    #[serde(default)]
    pub transform_response: bool,
}

impl Default for TransformAction {
    fn default() -> Self {
        Self {
            set_fields: HashMap::new(),
            remove_fields: Vec::new(),
            transform_request: true,
            transform_response: false,
        }
    }
}

impl TransformAction {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_field(mut self, key: impl Into<String>, value: Value) -> Self {
        self.set_fields.insert(key.into(), value);
        self
    }

    pub fn remove_field(mut self, key: impl Into<String>) -> Self {
        self.remove_fields.push(key.into());
        self
    }

    /// Execute transform on request.
    pub fn execute_request(
        &self,
        _ctx: &InspectionContext,
        request: &mut JsonRpcRequest,
    ) -> ActionResult {
        if !self.transform_request {
            return ActionResult::Continue;
        }

        if let Some(Value::Object(ref mut map)) = request.params {
            // Remove fields
            for field in &self.remove_fields {
                map.remove(field);
            }
            // Set fields
            for (key, value) in &self.set_fields {
                map.insert(key.clone(), value.clone());
            }
            return ActionResult::Modified;
        }

        ActionResult::Continue
    }

    /// Execute transform on response.
    pub fn execute_response(
        &self,
        _ctx: &InspectionContext,
        response: &mut JsonRpcResponse,
    ) -> ActionResult {
        if !self.transform_response {
            return ActionResult::Continue;
        }

        if let Some(Value::Object(ref mut map)) = response.result {
            // Remove fields
            for field in &self.remove_fields {
                map.remove(field);
            }
            // Set fields
            for (key, value) in &self.set_fields {
                map.insert(key.clone(), value.clone());
            }
            return ActionResult::Modified;
        }

        ActionResult::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn test_context() -> InspectionContext {
        InspectionContext::new(
            "req-1".to_string(),
            "user@example.com".to_string(),
            "session-1".to_string(),
        )
        .with_tool("github:create_issue".to_string())
    }

    #[test]
    fn test_block_action() {
        let ctx = test_context();
        let action = BlockAction::new().with_message("Custom block message");

        let result = action.execute(&ctx, "test-policy");
        match result {
            ActionResult::Block(error) => {
                assert_eq!(error.code, error_codes::AUTHORIZATION_DENIED);
                assert_eq!(error.message, "Custom block message");
            }
            _ => panic!("Expected block result"),
        }
    }

    #[test]
    fn test_redact_action_sensitive_keys() {
        let ctx = test_context();
        let action = RedactAction::new();

        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({
            "name": "github:create",
            "arguments": {
                "repo": "owner/repo",
                "password": "secret123",
                "api_key": "key456"
            }
        }));

        let result = action.execute_request(&ctx, &mut request);
        assert!(matches!(result, ActionResult::Modified));

        let params = request.params.unwrap();
        assert_eq!(params["arguments"]["repo"], "owner/repo");
        assert_eq!(params["arguments"]["password"], "[REDACTED]");
        assert_eq!(params["arguments"]["api_key"], "[REDACTED]");
    }

    #[test]
    fn test_redact_action_patterns() {
        let ctx = test_context();
        let action = RedactAction::new()
            .with_pattern(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Z|a-z]{2,}\b");

        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({
            "message": "Contact admin@example.com for help"
        }));

        action.execute_request(&ctx, &mut request);

        let params = request.params.unwrap();
        assert_eq!(params["message"], "Contact [REDACTED] for help");
    }

    #[tokio::test]
    async fn test_rate_limit_action() {
        let config = RateLimitAction::new(2, Duration::from_secs(60));
        let limiter = RateLimiter::new(config);

        let ctx = test_context();

        // First two requests should pass
        assert!(matches!(limiter.check(&ctx).await, ActionResult::Continue));
        assert!(matches!(limiter.check(&ctx).await, ActionResult::Continue));

        // Third request should be rate limited
        assert!(matches!(limiter.check(&ctx).await, ActionResult::Block(_)));
    }

    #[test]
    fn test_transform_action() {
        let ctx = test_context();
        let action = TransformAction::new()
            .set_field("injected", json!("value"))
            .remove_field("remove_me");

        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({
            "keep": "this",
            "remove_me": "gone"
        }));

        let result = action.execute_request(&ctx, &mut request);
        assert!(matches!(result, ActionResult::Modified));

        let params = request.params.unwrap();
        assert_eq!(params["keep"], "this");
        assert_eq!(params["injected"], "value");
        assert!(params.get("remove_me").is_none());
    }
}
