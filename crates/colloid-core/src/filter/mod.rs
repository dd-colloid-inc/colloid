//! Request and response filtering.
//!
//! Provides a pipeline for filtering MCP requests and responses,
//! supporting policy enforcement and data redaction.

use async_trait::async_trait;
use serde_json::Value;

use crate::protocol::error_codes;
use crate::{JsonRpcError, JsonRpcRequest, JsonRpcResponse, Result};

/// Context passed to filters.
#[derive(Debug, Clone)]
pub struct FilterContext {
    /// User identity subject
    pub subject: String,
    /// User roles
    pub roles: Vec<String>,
    /// Session ID
    pub session_id: String,
    /// Target server ID (if applicable)
    pub server_id: Option<String>,
}

impl FilterContext {
    pub fn new(subject: String, roles: Vec<String>, session_id: String) -> Self {
        Self {
            subject,
            roles,
            session_id,
            server_id: None,
        }
    }

    pub fn with_server(mut self, server_id: String) -> Self {
        self.server_id = Some(server_id);
        self
    }

    /// Check if the context has a specific role.
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role)
    }
}

/// Action to take after filtering.
#[derive(Debug, Clone)]
pub enum FilterAction {
    /// Continue processing the request
    Continue,
    /// Block the request with an error
    Block(JsonRpcError),
    /// Request was modified, continue processing
    Modified,
}

/// Trait for request filters.
#[async_trait]
pub trait RequestFilter: Send + Sync {
    /// Filter a request before it's processed.
    async fn filter_request(
        &self,
        ctx: &FilterContext,
        request: &mut JsonRpcRequest,
    ) -> Result<FilterAction>;

    /// Filter name for logging.
    fn name(&self) -> &'static str;
}

/// Trait for response filters.
#[async_trait]
pub trait ResponseFilter: Send + Sync {
    /// Filter a response before it's returned.
    async fn filter_response(
        &self,
        ctx: &FilterContext,
        response: &mut JsonRpcResponse,
    ) -> Result<()>;

    /// Filter name for logging.
    fn name(&self) -> &'static str;
}

/// Policy rule for request filtering.
#[derive(Debug, Clone)]
pub struct PolicyRule {
    /// Rule name for logging
    pub name: String,
    /// Action to take when rule matches
    pub action: PolicyAction,
    /// Tool pattern to match (glob-like: "server:*", "*:tool", "server:tool")
    pub tool_pattern: Option<String>,
    /// Methods to match
    pub methods: Option<Vec<String>>,
    /// Roles that bypass this rule
    pub unless_roles: Vec<String>,
}

/// Policy action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PolicyAction {
    /// Allow the request
    Allow,
    /// Deny the request
    Deny,
}

impl PolicyRule {
    /// Check if this rule matches the given request.
    pub fn matches(&self, method: &str, tool_name: Option<&str>, roles: &[String]) -> bool {
        // Check role bypass
        for role in &self.unless_roles {
            if roles.iter().any(|r| r == role) {
                return false;
            }
        }

        // Check method match
        if let Some(ref methods) = self.methods {
            if !methods.iter().any(|m| m == method) {
                return false;
            }
        }

        // Check tool pattern match
        if let Some(ref pattern) = self.tool_pattern {
            if let Some(name) = tool_name {
                return Self::matches_pattern(pattern, name);
            }
            return false;
        }

        true
    }

    fn matches_pattern(pattern: &str, name: &str) -> bool {
        if pattern == "*" {
            return true;
        }

        if let Some(prefix) = pattern.strip_suffix(":*") {
            // Match server prefix: "github:*" matches "github:anything"
            return name.starts_with(prefix) && name.chars().nth(prefix.len()) == Some(':');
        }

        if let Some(suffix) = pattern.strip_prefix("*:") {
            // Match tool suffix: "*:list" matches "anything:list"
            return name.ends_with(&format!(":{}", suffix));
        }

        // Exact match
        pattern == name
    }
}

/// Policy-based request filter.
pub struct PolicyFilter {
    rules: Vec<PolicyRule>,
}

impl PolicyFilter {
    pub fn new(rules: Vec<PolicyRule>) -> Self {
        Self { rules }
    }

    /// Add a rule to the filter.
    pub fn add_rule(&mut self, rule: PolicyRule) {
        self.rules.push(rule);
    }

    fn extract_tool_name(&self, request: &JsonRpcRequest) -> Option<String> {
        if request.method != "tools/call" {
            return None;
        }

        request.params.as_ref().and_then(|p| {
            p.get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        })
    }
}

#[async_trait]
impl RequestFilter for PolicyFilter {
    async fn filter_request(
        &self,
        ctx: &FilterContext,
        request: &mut JsonRpcRequest,
    ) -> Result<FilterAction> {
        let tool_name = self.extract_tool_name(request);

        for rule in &self.rules {
            if rule.matches(&request.method, tool_name.as_deref(), &ctx.roles) {
                match rule.action {
                    PolicyAction::Deny => {
                        tracing::warn!(
                            rule = %rule.name,
                            method = %request.method,
                            tool = ?tool_name,
                            subject = %ctx.subject,
                            "Request blocked by policy"
                        );
                        return Ok(FilterAction::Block(JsonRpcError::new(
                            error_codes::AUTHORIZATION_DENIED,
                            format!("Request blocked by policy: {}", rule.name),
                        )));
                    }
                    PolicyAction::Allow => {
                        // Explicit allow, skip remaining rules
                        return Ok(FilterAction::Continue);
                    }
                }
            }
        }

        Ok(FilterAction::Continue)
    }

    fn name(&self) -> &'static str {
        "PolicyFilter"
    }
}

/// Redaction filter for masking sensitive data.
pub struct RedactionFilter {
    /// Patterns to redact (regex strings)
    patterns: Vec<regex::Regex>,
    /// Keys to always redact in JSON objects
    sensitive_keys: Vec<String>,
}

impl RedactionFilter {
    pub fn new() -> Self {
        Self {
            patterns: Vec::new(),
            sensitive_keys: vec![
                "password".to_string(),
                "secret".to_string(),
                "token".to_string(),
                "api_key".to_string(),
                "apiKey".to_string(),
                "authorization".to_string(),
                "credentials".to_string(),
            ],
        }
    }

    /// Add a regex pattern to redact.
    pub fn add_pattern(&mut self, pattern: &str) -> Result<()> {
        let regex = regex::Regex::new(pattern)
            .map_err(|e| crate::CoreError::ValidationError(format!("Invalid regex: {}", e)))?;
        self.patterns.push(regex);
        Ok(())
    }

    /// Add a sensitive key to always redact.
    pub fn add_sensitive_key(&mut self, key: String) {
        self.sensitive_keys.push(key);
    }

    fn redact_value(&self, value: Value) -> Value {
        match value {
            Value::String(s) => {
                let mut redacted = s;
                for pattern in &self.patterns {
                    redacted = pattern.replace_all(&redacted, "[REDACTED]").to_string();
                }
                Value::String(redacted)
            }
            Value::Object(map) => {
                let redacted_map: serde_json::Map<String, Value> = map
                    .into_iter()
                    .map(|(k, v)| {
                        let redacted_v = if self.is_sensitive_key(&k) {
                            Value::String("[REDACTED]".to_string())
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
        self.sensitive_keys
            .iter()
            .any(|k| key_lower.contains(&k.to_lowercase()))
    }
}

impl Default for RedactionFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl RequestFilter for RedactionFilter {
    async fn filter_request(
        &self,
        _ctx: &FilterContext,
        request: &mut JsonRpcRequest,
    ) -> Result<FilterAction> {
        if let Some(params) = request.params.take() {
            request.params = Some(self.redact_value(params));
            return Ok(FilterAction::Modified);
        }
        Ok(FilterAction::Continue)
    }

    fn name(&self) -> &'static str {
        "RedactionFilter"
    }
}

#[async_trait]
impl ResponseFilter for RedactionFilter {
    async fn filter_response(
        &self,
        _ctx: &FilterContext,
        response: &mut JsonRpcResponse,
    ) -> Result<()> {
        if let Some(ref mut result) = response.result {
            *result = self.redact_value(result.clone());
        }
        Ok(())
    }

    fn name(&self) -> &'static str {
        "RedactionFilter"
    }
}

/// Filter pipeline that chains multiple filters.
pub struct FilterPipeline {
    request_filters: Vec<Box<dyn RequestFilter>>,
    response_filters: Vec<Box<dyn ResponseFilter>>,
}

impl FilterPipeline {
    pub fn new() -> Self {
        Self {
            request_filters: Vec::new(),
            response_filters: Vec::new(),
        }
    }

    /// Add a request filter to the pipeline.
    pub fn add_request_filter<F: RequestFilter + 'static>(&mut self, filter: F) {
        self.request_filters.push(Box::new(filter));
    }

    /// Add a response filter to the pipeline.
    pub fn add_response_filter<F: ResponseFilter + 'static>(&mut self, filter: F) {
        self.response_filters.push(Box::new(filter));
    }

    /// Run all request filters.
    pub async fn filter_request(
        &self,
        ctx: &FilterContext,
        request: &mut JsonRpcRequest,
    ) -> Result<FilterAction> {
        for filter in &self.request_filters {
            match filter.filter_request(ctx, request).await? {
                FilterAction::Block(error) => {
                    tracing::debug!(filter = filter.name(), "Request blocked");
                    return Ok(FilterAction::Block(error));
                }
                FilterAction::Continue | FilterAction::Modified => {
                    // Continue to next filter
                }
            }
        }
        Ok(FilterAction::Continue)
    }

    /// Run all response filters.
    pub async fn filter_response(
        &self,
        ctx: &FilterContext,
        response: &mut JsonRpcResponse,
    ) -> Result<()> {
        for filter in &self.response_filters {
            filter.filter_response(ctx, response).await?;
        }
        Ok(())
    }
}

impl Default for FilterPipeline {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_policy_rule_exact_match() {
        let rule = PolicyRule {
            name: "block-dangerous".to_string(),
            action: PolicyAction::Deny,
            tool_pattern: Some("system:exec".to_string()),
            methods: None,
            unless_roles: vec![],
        };

        assert!(rule.matches("tools/call", Some("system:exec"), &[]));
        assert!(!rule.matches("tools/call", Some("system:list"), &[]));
    }

    #[test]
    fn test_policy_rule_prefix_match() {
        let rule = PolicyRule {
            name: "block-system".to_string(),
            action: PolicyAction::Deny,
            tool_pattern: Some("system:*".to_string()),
            methods: None,
            unless_roles: vec![],
        };

        assert!(rule.matches("tools/call", Some("system:exec"), &[]));
        assert!(rule.matches("tools/call", Some("system:list"), &[]));
        assert!(!rule.matches("tools/call", Some("github:create"), &[]));
    }

    #[test]
    fn test_policy_rule_suffix_match() {
        let rule = PolicyRule {
            name: "block-exec".to_string(),
            action: PolicyAction::Deny,
            tool_pattern: Some("*:exec".to_string()),
            methods: None,
            unless_roles: vec![],
        };

        assert!(rule.matches("tools/call", Some("system:exec"), &[]));
        assert!(rule.matches("tools/call", Some("docker:exec"), &[]));
        assert!(!rule.matches("tools/call", Some("system:list"), &[]));
    }

    #[test]
    fn test_policy_rule_role_bypass() {
        let rule = PolicyRule {
            name: "block-unless-admin".to_string(),
            action: PolicyAction::Deny,
            tool_pattern: Some("system:*".to_string()),
            methods: None,
            unless_roles: vec!["admin".to_string()],
        };

        assert!(rule.matches("tools/call", Some("system:exec"), &[]));
        assert!(!rule.matches("tools/call", Some("system:exec"), &["admin".to_string()]));
    }

    #[test]
    fn test_redaction_filter_sensitive_keys() {
        let filter = RedactionFilter::new();

        let input = json!({
            "username": "john",
            "password": "secret123",
            "api_key": "xyz789",
            "data": {
                "token": "abc456"
            }
        });

        let redacted = filter.redact_value(input);

        assert_eq!(redacted["username"], "john");
        assert_eq!(redacted["password"], "[REDACTED]");
        assert_eq!(redacted["api_key"], "[REDACTED]");
        assert_eq!(redacted["data"]["token"], "[REDACTED]");
    }

    #[test]
    fn test_redaction_filter_pattern() {
        let mut filter = RedactionFilter::new();
        filter
            .add_pattern(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Z|a-z]{2,}\b")
            .unwrap();

        let input = json!({
            "message": "Contact user@example.com for help"
        });

        let redacted = filter.redact_value(input);

        assert_eq!(redacted["message"], "Contact [REDACTED] for help");
    }

    #[tokio::test]
    async fn test_policy_filter_blocks_request() {
        let rules = vec![PolicyRule {
            name: "block-system".to_string(),
            action: PolicyAction::Deny,
            tool_pattern: Some("system:*".to_string()),
            methods: Some(vec!["tools/call".to_string()]),
            unless_roles: vec![],
        }];

        let filter = PolicyFilter::new(rules);
        let ctx = FilterContext::new(
            "user@example.com".to_string(),
            vec![],
            "session-1".to_string(),
        );

        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({"name": "system:exec", "arguments": {}}));

        let action = filter.filter_request(&ctx, &mut request).await.unwrap();

        match action {
            FilterAction::Block(error) => {
                assert_eq!(error.code, error_codes::AUTHORIZATION_DENIED);
            }
            _ => panic!("Expected request to be blocked"),
        }
    }

    #[tokio::test]
    async fn test_filter_pipeline() {
        let rules = vec![PolicyRule {
            name: "allow-github".to_string(),
            action: PolicyAction::Allow,
            tool_pattern: Some("github:*".to_string()),
            methods: None,
            unless_roles: vec![],
        }];

        let mut pipeline = FilterPipeline::new();
        pipeline.add_request_filter(PolicyFilter::new(rules));
        pipeline.add_request_filter(RedactionFilter::new());

        let ctx = FilterContext::new(
            "user@example.com".to_string(),
            vec![],
            "session-1".to_string(),
        );

        let mut request = JsonRpcRequest::new(2_i64, "tools/call");
        request.params =
            Some(json!({"name": "github:create", "arguments": {"password": "secret"}}));

        let action = pipeline.filter_request(&ctx, &mut request).await.unwrap();

        // Should continue (allowed by policy, redacted by redaction filter)
        assert!(matches!(action, FilterAction::Continue));

        // Password should be redacted
        let params = request.params.as_ref().unwrap();
        assert_eq!(params["arguments"]["password"], "[REDACTED]");
    }
}
