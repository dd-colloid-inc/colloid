//! MCP Call Inspection module.
//!
//! Provides comprehensive inspection, logging, and policy enforcement for MCP calls.
//! This module enables:
//! - Real-time inspection of all MCP requests and responses
//! - Policy-based blocking, rate limiting, and alerting
//! - Sensitive data redaction
//! - Comprehensive audit logging
//! - Metrics collection per tool/user

mod actions;
mod config;
mod engine;
mod logger;
mod matcher;
mod metrics;

pub use actions::{
    AlertAction, BlockAction, InspectionAction, LogAction, RateLimitAction, RedactAction,
    TransformAction,
};
pub use config::{
    AlertConfig, InspectionConfig, InspectionPolicyConfig, MatchCondition, RateLimitPolicyConfig,
    RedactConfig,
};
pub use engine::{InspectionEngine, InspectionEngineBuilder, InspectionResult};
pub use logger::{InspectionEvent, InspectionEventType, InspectionLogger};
pub use matcher::{ArgumentMatcher, MethodMatcher, PatternMatcher, RoleMatcher, ToolMatcher};
pub use metrics::InspectionMetrics;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Inspection context for a single request.
#[derive(Debug, Clone)]
pub struct InspectionContext {
    /// Request ID
    pub request_id: String,
    /// User subject (email, ID, etc.)
    pub subject: String,
    /// User roles
    pub roles: Vec<String>,
    /// Session ID
    pub session_id: String,
    /// Target server ID (for tool calls)
    pub server_id: Option<String>,
    /// Tool name (for tools/call method)
    pub tool_name: Option<String>,
    /// Client IP address
    pub client_ip: Option<String>,
    /// Request timestamp
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// Additional metadata
    pub metadata: HashMap<String, String>,
}

impl InspectionContext {
    pub fn new(request_id: String, subject: String, session_id: String) -> Self {
        Self {
            request_id,
            subject,
            roles: Vec::new(),
            session_id,
            server_id: None,
            tool_name: None,
            client_ip: None,
            timestamp: chrono::Utc::now(),
            metadata: HashMap::new(),
        }
    }

    pub fn with_roles(mut self, roles: Vec<String>) -> Self {
        self.roles = roles;
        self
    }

    pub fn with_server(mut self, server_id: String) -> Self {
        self.server_id = Some(server_id);
        self
    }

    pub fn with_tool(mut self, tool_name: String) -> Self {
        self.tool_name = Some(tool_name);
        self
    }

    pub fn with_client_ip(mut self, ip: String) -> Self {
        self.client_ip = Some(ip);
        self
    }

    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }

    /// Check if context has a specific role.
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role || r == "*")
    }

    /// Check if context has any of the given roles.
    pub fn has_any_role(&self, roles: &[String]) -> bool {
        roles.iter().any(|r| self.has_role(r))
    }
}

/// Inspection policy that defines rules for MCP call inspection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectionPolicy {
    /// Unique policy name
    pub name: String,
    /// Policy description
    #[serde(default)]
    pub description: Option<String>,
    /// Whether policy is enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Priority (higher = evaluated first)
    #[serde(default)]
    pub priority: i32,
    /// Match conditions (all must match)
    pub match_conditions: Vec<MatchCondition>,
    /// Actions to execute when matched
    pub actions: Vec<InspectionAction>,
    /// Roles that bypass this policy
    #[serde(default)]
    pub bypass_roles: Vec<String>,
}

fn default_enabled() -> bool {
    true
}

impl InspectionPolicy {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            enabled: true,
            priority: 0,
            match_conditions: Vec::new(),
            actions: Vec::new(),
            bypass_roles: Vec::new(),
        }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_condition(mut self, condition: MatchCondition) -> Self {
        self.match_conditions.push(condition);
        self
    }

    pub fn with_action(mut self, action: InspectionAction) -> Self {
        self.actions.push(action);
        self
    }

    pub fn with_bypass_role(mut self, role: impl Into<String>) -> Self {
        self.bypass_roles.push(role.into());
        self
    }

    /// Check if this policy should be bypassed for the given context.
    pub fn should_bypass(&self, ctx: &InspectionContext) -> bool {
        if !self.enabled {
            return true;
        }
        ctx.has_any_role(&self.bypass_roles)
    }
}

/// Statistics about inspection processing.
#[derive(Debug, Clone, Default, Serialize)]
pub struct InspectionStats {
    /// Total requests inspected
    pub total_inspected: u64,
    /// Requests blocked by policy
    pub blocked: u64,
    /// Requests with redacted data
    pub redacted: u64,
    /// Rate limit rejections
    pub rate_limited: u64,
    /// Alerts triggered
    pub alerts_triggered: u64,
    /// Policy match counts by name
    pub policy_matches: HashMap<String, u64>,
    /// Tool call counts
    pub tool_calls: HashMap<String, u64>,
    /// User request counts
    pub user_requests: HashMap<String, u64>,
}

impl InspectionStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_inspection(&mut self) {
        self.total_inspected += 1;
    }

    pub fn record_blocked(&mut self) {
        self.blocked += 1;
    }

    pub fn record_redacted(&mut self) {
        self.redacted += 1;
    }

    pub fn record_rate_limited(&mut self) {
        self.rate_limited += 1;
    }

    pub fn record_alert(&mut self) {
        self.alerts_triggered += 1;
    }

    pub fn record_policy_match(&mut self, policy_name: &str) {
        *self
            .policy_matches
            .entry(policy_name.to_string())
            .or_insert(0) += 1;
    }

    pub fn record_tool_call(&mut self, tool_name: &str) {
        *self.tool_calls.entry(tool_name.to_string()).or_insert(0) += 1;
    }

    pub fn record_user_request(&mut self, subject: &str) {
        *self.user_requests.entry(subject.to_string()).or_insert(0) += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inspection_context_roles() {
        let ctx = InspectionContext::new(
            "req-1".to_string(),
            "user@example.com".to_string(),
            "session-1".to_string(),
        )
        .with_roles(vec!["admin".to_string(), "developer".to_string()]);

        assert!(ctx.has_role("admin"));
        assert!(ctx.has_role("developer"));
        assert!(!ctx.has_role("viewer"));
        assert!(ctx.has_any_role(&["admin".to_string(), "viewer".to_string()]));
    }

    #[test]
    fn test_inspection_policy_bypass() {
        let policy = InspectionPolicy::new("test-policy").with_bypass_role("admin");

        let admin_ctx = InspectionContext::new(
            "req-1".to_string(),
            "admin@example.com".to_string(),
            "session-1".to_string(),
        )
        .with_roles(vec!["admin".to_string()]);

        let user_ctx = InspectionContext::new(
            "req-2".to_string(),
            "user@example.com".to_string(),
            "session-2".to_string(),
        )
        .with_roles(vec!["user".to_string()]);

        assert!(policy.should_bypass(&admin_ctx));
        assert!(!policy.should_bypass(&user_ctx));
    }

    #[test]
    fn test_inspection_stats() {
        let mut stats = InspectionStats::new();

        stats.record_inspection();
        stats.record_inspection();
        stats.record_blocked();
        stats.record_policy_match("block-dangerous");
        stats.record_tool_call("github:create_issue");
        stats.record_tool_call("github:create_issue");
        stats.record_user_request("user@example.com");

        assert_eq!(stats.total_inspected, 2);
        assert_eq!(stats.blocked, 1);
        assert_eq!(stats.policy_matches.get("block-dangerous"), Some(&1));
        assert_eq!(stats.tool_calls.get("github:create_issue"), Some(&2));
        assert_eq!(stats.user_requests.get("user@example.com"), Some(&1));
    }
}
