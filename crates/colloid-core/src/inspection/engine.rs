//! Inspection engine that orchestrates policy evaluation and action execution.
//!
//! The engine is the main entry point for MCP call inspection.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

use super::actions::{ActionResult, InspectionAction, RateLimiter};
use super::config::{InspectionConfig, MatchCondition};
use super::logger::InspectionLogger;
use super::matcher::ArgumentMatcher;
use super::metrics::InspectionMetrics;
use super::{InspectionContext, InspectionPolicy};
use crate::{JsonRpcError, JsonRpcRequest, JsonRpcResponse, Result};

/// Result of inspection processing.
#[derive(Debug)]
pub enum InspectionResult {
    /// Request should continue processing
    Continue,
    /// Request was modified (e.g., redacted)
    Modified,
    /// Request should be blocked
    Block(JsonRpcError),
}

/// The inspection engine that processes all MCP calls.
pub struct InspectionEngine {
    /// Whether inspection is enabled
    enabled: bool,
    /// Inspection policies (sorted by priority)
    policies: Vec<InspectionPolicy>,
    /// Rate limiters by policy name
    rate_limiters: RwLock<HashMap<String, Arc<RateLimiter>>>,
    /// Inspection logger
    logger: Arc<InspectionLogger>,
    /// Inspection metrics
    metrics: Arc<InspectionMetrics>,
}

impl InspectionEngine {
    /// Create a new inspection engine.
    pub fn new() -> Self {
        Self {
            enabled: true,
            policies: Vec::new(),
            rate_limiters: RwLock::new(HashMap::new()),
            logger: Arc::new(InspectionLogger::default()),
            metrics: Arc::new(InspectionMetrics::new()),
        }
    }

    /// Create from configuration.
    pub fn from_config(config: &InspectionConfig) -> Self {
        let mut engine = Self::new();
        engine.enabled = config.enabled;

        // Load policies
        for policy_config in &config.policies {
            engine.add_policy(policy_config.to_policy());
        }

        // Sort by priority (highest first)
        engine.policies.sort_by(|a, b| b.priority.cmp(&a.priority));

        engine
    }

    /// Add a policy to the engine.
    pub fn add_policy(&mut self, policy: InspectionPolicy) {
        self.policies.push(policy);
        // Re-sort by priority
        self.policies.sort_by(|a, b| b.priority.cmp(&a.priority));
    }

    /// Remove a policy by name.
    pub fn remove_policy(&mut self, name: &str) -> Option<InspectionPolicy> {
        if let Some(idx) = self.policies.iter().position(|p| p.name == name) {
            Some(self.policies.remove(idx))
        } else {
            None
        }
    }

    /// Get all policies.
    pub fn policies(&self) -> &[InspectionPolicy] {
        &self.policies
    }

    /// Get logger.
    pub fn logger(&self) -> &Arc<InspectionLogger> {
        &self.logger
    }

    /// Get metrics.
    pub fn metrics(&self) -> &Arc<InspectionMetrics> {
        &self.metrics
    }

    /// Enable or disable inspection.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Check if inspection is enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Inspect an incoming request.
    pub async fn inspect_request(
        &self,
        ctx: &InspectionContext,
        request: &mut JsonRpcRequest,
    ) -> Result<InspectionResult> {
        if !self.enabled {
            return Ok(InspectionResult::Continue);
        }

        let start = Instant::now();
        self.metrics.record_inspection();

        // Log request received
        self.logger.log_request_received(ctx, request).await;

        // Record tool call if applicable
        if let Some(ref tool) = ctx.tool_name {
            self.metrics.record_tool_call(tool).await;
        }

        // Record user request
        self.metrics.record_user_request(&ctx.subject).await;

        // Extract tool name for matching
        let tool_name = self.extract_tool_name(request);

        // Evaluate policies
        let mut modified = false;
        for policy in &self.policies {
            // Check bypass
            if policy.should_bypass(ctx) {
                continue;
            }

            // Check if policy matches
            if !self.matches_policy(ctx, request, &tool_name, policy) {
                continue;
            }

            // Policy matched
            self.metrics.record_policy_match(&policy.name).await;

            // Execute actions
            for action in &policy.actions {
                let result = self
                    .execute_request_action(ctx, request, action, &policy.name)
                    .await;

                match result {
                    ActionResult::Continue => {}
                    ActionResult::Modified => {
                        modified = true;
                    }
                    ActionResult::Block(error) => {
                        self.metrics.record_blocked();
                        self.logger
                            .log_request_blocked(ctx, &policy.name, &error.message)
                            .await;

                        let duration = start.elapsed();
                        self.metrics.record_latency(duration).await;

                        return Ok(InspectionResult::Block(error));
                    }
                    ActionResult::Alert(info) => {
                        self.metrics.record_alert();
                        self.logger
                            .log_alert_triggered(ctx, &policy.name, info.severity, &info.message)
                            .await;
                    }
                }
            }
        }

        let duration = start.elapsed();
        self.metrics.record_latency(duration).await;

        if modified {
            self.metrics.record_redacted();
            Ok(InspectionResult::Modified)
        } else {
            self.metrics.record_passed();
            self.logger
                .log_request_passed(ctx, &request.method, duration.as_micros() as u64)
                .await;
            Ok(InspectionResult::Continue)
        }
    }

    /// Inspect an outgoing response.
    pub async fn inspect_response(
        &self,
        ctx: &InspectionContext,
        response: &mut JsonRpcResponse,
    ) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }

        // Evaluate policies for response filtering
        for policy in &self.policies {
            if policy.should_bypass(ctx) {
                continue;
            }

            // For response inspection, we only check role and subject conditions
            let matches = policy.match_conditions.iter().all(|c| match c {
                MatchCondition::Role(matcher) => matcher.matches(&ctx.roles),
                MatchCondition::Subject(matcher) => matcher.matches(&ctx.subject),
                MatchCondition::All => true,
                _ => true, // Other conditions don't apply to responses
            });

            if !matches {
                continue;
            }

            // Execute response actions
            for action in &policy.actions {
                self.execute_response_action(ctx, response, action, &policy.name)
                    .await;
            }
        }

        Ok(())
    }

    /// Check if a policy matches the request.
    fn matches_policy(
        &self,
        ctx: &InspectionContext,
        request: &JsonRpcRequest,
        tool_name: &Option<String>,
        policy: &InspectionPolicy,
    ) -> bool {
        // All conditions must match (AND logic)
        for condition in &policy.match_conditions {
            let matches = match condition {
                MatchCondition::Tool(matcher) => {
                    if let Some(ref name) = tool_name {
                        matcher.matches(name)
                    } else {
                        false
                    }
                }
                MatchCondition::Method(matcher) => matcher.matches(&request.method),
                MatchCondition::Role(matcher) => matcher.matches(&ctx.roles),
                MatchCondition::Subject(matcher) => matcher.matches(&ctx.subject),
                MatchCondition::Argument(matcher) => {
                    if let Some(ref params) = request.params {
                        if let Some(args) = params.get("arguments") {
                            matcher.matches(args)
                        } else {
                            matcher.matches(params)
                        }
                    } else {
                        matches!(matcher, ArgumentMatcher::All)
                    }
                }
                MatchCondition::All => true,
            };

            if !matches {
                return false;
            }
        }

        true
    }

    /// Execute an action on a request.
    async fn execute_request_action(
        &self,
        ctx: &InspectionContext,
        request: &mut JsonRpcRequest,
        action: &InspectionAction,
        policy_name: &str,
    ) -> ActionResult {
        match action {
            InspectionAction::Block(block) => {
                self.logger
                    .log_policy_matched(ctx, policy_name, "block")
                    .await;
                block.execute(ctx, policy_name)
            }
            InspectionAction::Redact(redact) => {
                self.logger
                    .log_policy_matched(ctx, policy_name, "redact")
                    .await;
                redact.execute_request(ctx, request)
            }
            InspectionAction::RateLimit(rate_limit) => {
                self.logger
                    .log_policy_matched(ctx, policy_name, "rate_limit")
                    .await;

                // Get or create rate limiter
                let limiter = self
                    .get_or_create_rate_limiter(policy_name, rate_limit)
                    .await;
                let result = limiter.check(ctx).await;

                if matches!(result, ActionResult::Block(_)) {
                    self.metrics.record_rate_limited();
                    self.logger.log_rate_limited(ctx, policy_name).await;
                }

                result
            }
            InspectionAction::Alert(alert) => {
                self.logger
                    .log_policy_matched(ctx, policy_name, "alert")
                    .await;
                alert.execute(ctx, policy_name).await
            }
            InspectionAction::Log(log) => log.execute(ctx, policy_name, Some(request), None),
            InspectionAction::Transform(transform) => {
                self.logger
                    .log_policy_matched(ctx, policy_name, "transform")
                    .await;
                transform.execute_request(ctx, request)
            }
        }
    }

    /// Execute an action on a response.
    async fn execute_response_action(
        &self,
        ctx: &InspectionContext,
        response: &mut JsonRpcResponse,
        action: &InspectionAction,
        policy_name: &str,
    ) {
        match action {
            InspectionAction::Redact(redact) => {
                redact.execute_response(ctx, response);
            }
            InspectionAction::Log(log) => {
                log.execute(ctx, policy_name, None, Some(response));
            }
            InspectionAction::Transform(transform) => {
                transform.execute_response(ctx, response);
            }
            // Other actions don't apply to responses
            _ => {}
        }
    }

    /// Get or create a rate limiter for a policy.
    async fn get_or_create_rate_limiter(
        &self,
        policy_name: &str,
        config: &super::actions::RateLimitAction,
    ) -> Arc<RateLimiter> {
        let mut limiters = self.rate_limiters.write().await;

        if let Some(limiter) = limiters.get(policy_name) {
            return limiter.clone();
        }

        let limiter = Arc::new(RateLimiter::new(config.clone()));
        limiters.insert(policy_name.to_string(), limiter.clone());
        limiter
    }

    /// Extract tool name from request.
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

impl Default for InspectionEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for inspection engine.
pub struct InspectionEngineBuilder {
    engine: InspectionEngine,
}

impl InspectionEngineBuilder {
    pub fn new() -> Self {
        Self {
            engine: InspectionEngine::new(),
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.engine.enabled = enabled;
        self
    }

    pub fn with_policy(mut self, policy: InspectionPolicy) -> Self {
        self.engine.add_policy(policy);
        self
    }

    pub fn with_logger(mut self, logger: Arc<InspectionLogger>) -> Self {
        self.engine.logger = logger;
        self
    }

    pub fn with_metrics(mut self, metrics: Arc<InspectionMetrics>) -> Self {
        self.engine.metrics = metrics;
        self
    }

    pub fn build(mut self) -> InspectionEngine {
        // Sort policies by priority
        self.engine
            .policies
            .sort_by(|a, b| b.priority.cmp(&a.priority));
        self.engine
    }
}

impl Default for InspectionEngineBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspection::actions::{BlockAction, RedactAction};
    use crate::inspection::matcher::ToolMatcher;
    use crate::protocol::error_codes;
    use serde_json::json;

    fn test_context() -> InspectionContext {
        InspectionContext::new(
            "req-1".to_string(),
            "user@example.com".to_string(),
            "session-1".to_string(),
        )
        .with_roles(vec!["developer".to_string()])
    }

    #[tokio::test]
    async fn test_engine_disabled() {
        let mut engine = InspectionEngine::new();
        engine.set_enabled(false);

        let ctx = test_context();
        let mut request = JsonRpcRequest::new(1_i64, "tools/call");

        let result = engine.inspect_request(&ctx, &mut request).await.unwrap();
        assert!(matches!(result, InspectionResult::Continue));
    }

    #[tokio::test]
    async fn test_engine_block_policy() {
        let mut engine = InspectionEngine::new();

        // Add block policy for system:* tools
        let policy = InspectionPolicy::new("block-system")
            .with_condition(MatchCondition::Tool(ToolMatcher::glob("system:*")))
            .with_action(InspectionAction::Block(
                BlockAction::new().with_message("System tools blocked"),
            ));

        engine.add_policy(policy);

        let ctx = test_context().with_tool("system:exec".to_string());
        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({"name": "system:exec", "arguments": {}}));

        let result = engine.inspect_request(&ctx, &mut request).await.unwrap();

        match result {
            InspectionResult::Block(error) => {
                assert_eq!(error.code, error_codes::AUTHORIZATION_DENIED);
                assert!(error.message.contains("System tools blocked"));
            }
            _ => panic!("Expected block result"),
        }
    }

    #[tokio::test]
    async fn test_engine_bypass_role() {
        let mut engine = InspectionEngine::new();

        // Add block policy with admin bypass
        let policy = InspectionPolicy::new("block-system")
            .with_condition(MatchCondition::Tool(ToolMatcher::glob("system:*")))
            .with_action(InspectionAction::Block(BlockAction::new()))
            .with_bypass_role("admin");

        engine.add_policy(policy);

        // User without admin role - should be blocked
        let user_ctx = test_context().with_tool("system:exec".to_string());
        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({"name": "system:exec", "arguments": {}}));

        let result = engine
            .inspect_request(&user_ctx, &mut request)
            .await
            .unwrap();
        assert!(matches!(result, InspectionResult::Block(_)));

        // Admin user - should pass
        let admin_ctx = InspectionContext::new(
            "req-2".to_string(),
            "admin@example.com".to_string(),
            "session-2".to_string(),
        )
        .with_roles(vec!["admin".to_string()])
        .with_tool("system:exec".to_string());

        let mut request = JsonRpcRequest::new(2_i64, "tools/call");
        request.params = Some(json!({"name": "system:exec", "arguments": {}}));

        let result = engine
            .inspect_request(&admin_ctx, &mut request)
            .await
            .unwrap();
        assert!(matches!(result, InspectionResult::Continue));
    }

    #[tokio::test]
    async fn test_engine_redact_policy() {
        let mut engine = InspectionEngine::new();

        // Add redaction policy
        let policy = InspectionPolicy::new("redact-secrets")
            .with_condition(MatchCondition::All)
            .with_action(InspectionAction::Redact(RedactAction::new()));

        engine.add_policy(policy);

        let ctx = test_context();
        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({
            "name": "github:create",
            "arguments": {
                "repo": "owner/repo",
                "password": "secret123"
            }
        }));

        let result = engine.inspect_request(&ctx, &mut request).await.unwrap();
        assert!(matches!(result, InspectionResult::Modified));

        // Password should be redacted
        let params = request.params.unwrap();
        assert_eq!(params["arguments"]["password"], "[REDACTED]");
        assert_eq!(params["arguments"]["repo"], "owner/repo");
    }

    #[tokio::test]
    async fn test_engine_priority() {
        let mut engine = InspectionEngine::new();

        // Lower priority policy (should not execute if higher priority blocks)
        let low_policy = InspectionPolicy::new("low-priority")
            .with_priority(0)
            .with_condition(MatchCondition::Tool(ToolMatcher::all()))
            .with_action(InspectionAction::Redact(RedactAction::new()));

        // Higher priority policy (blocks)
        let high_policy = InspectionPolicy::new("high-priority")
            .with_priority(100)
            .with_condition(MatchCondition::Tool(ToolMatcher::glob("system:*")))
            .with_action(InspectionAction::Block(BlockAction::new()));

        engine.add_policy(low_policy);
        engine.add_policy(high_policy);

        // Verify high priority is first
        assert_eq!(engine.policies()[0].name, "high-priority");
        assert_eq!(engine.policies()[1].name, "low-priority");

        let ctx = test_context().with_tool("system:exec".to_string());
        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({"name": "system:exec", "arguments": {}}));

        let result = engine.inspect_request(&ctx, &mut request).await.unwrap();
        assert!(matches!(result, InspectionResult::Block(_)));
    }

    #[tokio::test]
    async fn test_engine_metrics() {
        let engine = InspectionEngine::new();

        let ctx = test_context().with_tool("github:create".to_string());
        let mut request = JsonRpcRequest::new(1_i64, "tools/call");
        request.params = Some(json!({"name": "github:create", "arguments": {}}));

        // Make some requests
        engine
            .inspect_request(&ctx, &mut request.clone())
            .await
            .unwrap();
        engine
            .inspect_request(&ctx, &mut request.clone())
            .await
            .unwrap();

        let metrics = engine.metrics();
        assert_eq!(metrics.total_inspected(), 2);
        assert_eq!(metrics.total_passed(), 2);

        let tool_calls = metrics.tool_calls().await;
        assert_eq!(tool_calls.get("github:create"), Some(&2));
    }
}
