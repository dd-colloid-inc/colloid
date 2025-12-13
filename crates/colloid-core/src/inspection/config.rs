//! Configuration types for MCP Call Inspection.
//!
//! Supports YAML configuration for defining inspection policies.

use serde::{Deserialize, Serialize};
use std::time::Duration;

use super::actions::{
    AlertAction, AlertSeverity, BlockAction, InspectionAction, LogAction, LogLevel,
    RateLimitAction, RateLimitKeyType, RedactAction, TransformAction,
};
use super::matcher::{ArgumentMatcher, MethodMatcher, RoleMatcher, SubjectMatcher, ToolMatcher};
use super::InspectionPolicy;

/// Root inspection configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InspectionConfig {
    /// Whether inspection is enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// Global log level for inspection
    #[serde(default)]
    pub log_level: LogLevel,

    /// Whether to log all requests (verbose mode)
    #[serde(default)]
    pub log_all_requests: bool,

    /// Policies to apply
    #[serde(default)]
    pub policies: Vec<InspectionPolicyConfig>,

    /// Global redaction settings
    #[serde(default)]
    pub redaction: Option<RedactConfig>,

    /// Global rate limiting
    #[serde(default)]
    pub rate_limit: Option<RateLimitPolicyConfig>,

    /// Alert configuration
    #[serde(default)]
    pub alerts: Option<AlertConfig>,
}

fn default_enabled() -> bool {
    true
}

impl InspectionConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_policy(mut self, policy: InspectionPolicyConfig) -> Self {
        self.policies.push(policy);
        self
    }

    pub fn with_redaction(mut self, redaction: RedactConfig) -> Self {
        self.redaction = Some(redaction);
        self
    }

    pub fn with_rate_limit(mut self, rate_limit: RateLimitPolicyConfig) -> Self {
        self.rate_limit = Some(rate_limit);
        self
    }

    /// Convert to domain policies.
    pub fn to_policies(&self) -> Vec<InspectionPolicy> {
        self.policies.iter().map(|p| p.to_policy()).collect()
    }
}

/// Policy configuration from YAML.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectionPolicyConfig {
    /// Policy name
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

    /// Match conditions
    #[serde(default, rename = "match")]
    pub match_conditions: MatchConfig,

    /// Actions to execute
    pub actions: Vec<ActionConfig>,

    /// Roles that bypass this policy
    #[serde(default)]
    pub bypass_roles: Vec<String>,
}

impl InspectionPolicyConfig {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            enabled: true,
            priority: 0,
            match_conditions: MatchConfig::default(),
            actions: Vec::new(),
            bypass_roles: Vec::new(),
        }
    }

    /// Convert to domain policy.
    pub fn to_policy(&self) -> InspectionPolicy {
        InspectionPolicy {
            name: self.name.clone(),
            description: self.description.clone(),
            enabled: self.enabled,
            priority: self.priority,
            match_conditions: self.match_conditions.to_conditions(),
            actions: self.actions.iter().map(|a| a.to_action()).collect(),
            bypass_roles: self.bypass_roles.clone(),
        }
    }
}

/// Match configuration from YAML.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MatchConfig {
    /// Tool patterns to match
    #[serde(default)]
    pub tools: Option<Vec<String>>,

    /// Methods to match
    #[serde(default)]
    pub methods: Option<Vec<String>>,

    /// Roles that must be present
    #[serde(default)]
    pub roles: Option<Vec<String>>,

    /// Roles that must NOT be present
    #[serde(default)]
    pub not_roles: Option<Vec<String>>,

    /// Subject patterns
    #[serde(default)]
    pub subjects: Option<Vec<String>>,

    /// Argument conditions
    #[serde(default)]
    pub arguments: Option<ArgumentMatchConfig>,
}

impl MatchConfig {
    /// Convert to match conditions.
    pub fn to_conditions(&self) -> Vec<MatchCondition> {
        let mut conditions = Vec::new();

        if let Some(ref tools) = self.tools {
            for tool in tools {
                conditions.push(MatchCondition::Tool(Self::parse_tool_matcher(tool)));
            }
        }

        if let Some(ref methods) = self.methods {
            conditions.push(MatchCondition::Method(MethodMatcher::any_of(
                methods.clone(),
            )));
        }

        if let Some(ref roles) = self.roles {
            conditions.push(MatchCondition::Role(RoleMatcher::has_any_role(
                roles.clone(),
            )));
        }

        if let Some(ref not_roles) = self.not_roles {
            for role in not_roles {
                conditions.push(MatchCondition::Role(RoleMatcher::not_role(role.clone())));
            }
        }

        if let Some(ref subjects) = self.subjects {
            for subject in subjects {
                conditions.push(MatchCondition::Subject(Self::parse_subject_matcher(
                    subject,
                )));
            }
        }

        if let Some(ref args) = self.arguments {
            conditions.extend(args.to_conditions());
        }

        // If no conditions, match all
        if conditions.is_empty() {
            conditions.push(MatchCondition::All);
        }

        conditions
    }

    fn parse_tool_matcher(pattern: &str) -> ToolMatcher {
        if pattern == "*" {
            ToolMatcher::all()
        } else if let Some(regex_pattern) = pattern.strip_prefix("regex:") {
            ToolMatcher::regex(regex_pattern)
        } else if pattern.contains('*') || pattern.contains('?') {
            ToolMatcher::glob(pattern)
        } else {
            ToolMatcher::exact(pattern)
        }
    }

    fn parse_subject_matcher(pattern: &str) -> SubjectMatcher {
        if pattern == "*" {
            SubjectMatcher::all()
        } else if pattern.starts_with("@") {
            SubjectMatcher::domain(pattern)
        } else if pattern.contains('*') {
            SubjectMatcher::glob(pattern)
        } else {
            SubjectMatcher::exact(pattern)
        }
    }
}

/// Argument match configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ArgumentMatchConfig {
    /// Path must exist
    #[serde(default)]
    pub path_exists: Option<Vec<String>>,

    /// Path must contain substring
    #[serde(default)]
    pub path_contains: Option<Vec<PathContainsConfig>>,

    /// Arguments must contain string
    #[serde(default)]
    pub contains: Option<Vec<String>>,

    /// Arguments size must not exceed
    #[serde(default)]
    pub max_size_bytes: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathContainsConfig {
    pub path: String,
    pub substring: String,
}

impl ArgumentMatchConfig {
    fn to_conditions(&self) -> Vec<MatchCondition> {
        let mut conditions = Vec::new();

        if let Some(ref paths) = self.path_exists {
            for path in paths {
                conditions.push(MatchCondition::Argument(ArgumentMatcher::path_exists(path)));
            }
        }

        if let Some(ref path_contains) = self.path_contains {
            for pc in path_contains {
                conditions.push(MatchCondition::Argument(ArgumentMatcher::path_contains(
                    &pc.path,
                    &pc.substring,
                )));
            }
        }

        if let Some(ref contains) = self.contains {
            for s in contains {
                conditions.push(MatchCondition::Argument(ArgumentMatcher::contains_string(
                    s,
                )));
            }
        }

        if let Some(max_size) = self.max_size_bytes {
            conditions.push(MatchCondition::Argument(ArgumentMatcher::size_exceeds(
                max_size,
            )));
        }

        conditions
    }
}

/// Match condition types.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MatchCondition {
    /// Match tool pattern
    Tool(ToolMatcher),
    /// Match method
    Method(MethodMatcher),
    /// Match role
    Role(RoleMatcher),
    /// Match subject
    Subject(SubjectMatcher),
    /// Match arguments
    Argument(ArgumentMatcher),
    /// Match all
    All,
}

/// Action configuration from YAML.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionConfig {
    /// Block the request
    Block {
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        error_code: Option<i32>,
    },
    /// Redact sensitive data
    Redact {
        #[serde(default)]
        fields: Vec<String>,
        #[serde(default)]
        patterns: Vec<String>,
        #[serde(default)]
        sensitive_keys: Vec<String>,
    },
    /// Rate limit
    RateLimit {
        max_requests: u32,
        #[serde(with = "humantime_serde")]
        window: Duration,
        #[serde(default)]
        key_type: RateLimitKeyType,
    },
    /// Send alert
    Alert {
        message: String,
        #[serde(default)]
        severity: AlertSeverity,
        #[serde(default)]
        webhook_url: Option<String>,
    },
    /// Log event
    Log {
        #[serde(default)]
        level: LogLevel,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        log_request: bool,
        #[serde(default)]
        log_response: bool,
    },
    /// Transform request/response
    Transform {
        #[serde(default)]
        set_fields: std::collections::HashMap<String, serde_json::Value>,
        #[serde(default)]
        remove_fields: Vec<String>,
    },
}

impl ActionConfig {
    /// Convert to domain action.
    pub fn to_action(&self) -> InspectionAction {
        match self {
            ActionConfig::Block {
                message,
                error_code,
            } => {
                let mut action = BlockAction::new();
                if let Some(msg) = message {
                    action = action.with_message(msg);
                }
                if let Some(code) = error_code {
                    action = action.with_code(*code);
                }
                InspectionAction::Block(action)
            }
            ActionConfig::Redact {
                fields,
                patterns,
                sensitive_keys,
            } => {
                let mut action = RedactAction::new();
                for field in fields {
                    action = action.with_field(field);
                }
                for pattern in patterns {
                    action = action.with_pattern(pattern);
                }
                for key in sensitive_keys {
                    action = action.with_sensitive_key(key);
                }
                InspectionAction::Redact(action)
            }
            ActionConfig::RateLimit {
                max_requests,
                window,
                key_type,
            } => {
                let action =
                    RateLimitAction::new(*max_requests, *window).with_key_type(key_type.clone());
                InspectionAction::RateLimit(action)
            }
            ActionConfig::Alert {
                message,
                severity,
                webhook_url,
            } => {
                let mut action = AlertAction::new(message).with_severity(*severity);
                if let Some(url) = webhook_url {
                    action = action.with_webhook(url);
                }
                InspectionAction::Alert(action)
            }
            ActionConfig::Log {
                level,
                message,
                log_request,
                log_response,
            } => {
                let mut action = LogAction::new().with_level(*level);
                if let Some(msg) = message {
                    action = action.with_message(msg);
                }
                if *log_request {
                    action = action.with_request_logging();
                }
                if *log_response {
                    action = action.with_response_logging();
                }
                InspectionAction::Log(action)
            }
            ActionConfig::Transform {
                set_fields,
                remove_fields,
            } => {
                let mut action = TransformAction::new();
                for (key, value) in set_fields {
                    action = action.set_field(key, value.clone());
                }
                for field in remove_fields {
                    action = action.remove_field(field);
                }
                InspectionAction::Transform(action)
            }
        }
    }
}

/// Global redaction configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RedactConfig {
    /// Fields to always redact
    #[serde(default)]
    pub fields: Vec<String>,

    /// Patterns to always redact
    #[serde(default)]
    pub patterns: Vec<String>,

    /// Additional sensitive keys
    #[serde(default)]
    pub sensitive_keys: Vec<String>,

    /// Redact in requests
    #[serde(default = "default_enabled")]
    pub redact_requests: bool,

    /// Redact in responses
    #[serde(default = "default_enabled")]
    pub redact_responses: bool,

    /// Redact in logs
    #[serde(default = "default_enabled")]
    pub redact_logs: bool,
}

/// Global rate limit configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitPolicyConfig {
    /// Default rate limit per user
    pub default_per_user: Option<RateLimitConfig>,

    /// Rate limits per tool pattern
    #[serde(default)]
    pub per_tool: Vec<ToolRateLimitConfig>,

    /// Rate limits per role
    #[serde(default)]
    pub per_role: Vec<RoleRateLimitConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub max_requests: u32,
    #[serde(with = "humantime_serde")]
    pub window: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolRateLimitConfig {
    pub tool_pattern: String,
    pub max_requests: u32,
    #[serde(with = "humantime_serde")]
    pub window: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleRateLimitConfig {
    pub role: String,
    pub max_requests: u32,
    #[serde(with = "humantime_serde")]
    pub window: Duration,
}

/// Alert configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AlertConfig {
    /// Default webhook URL for alerts
    #[serde(default)]
    pub default_webhook_url: Option<String>,

    /// Minimum severity to trigger webhook
    #[serde(default)]
    pub min_webhook_severity: AlertSeverity,

    /// Additional context fields to include
    #[serde(default)]
    pub include_context: Vec<String>,

    /// Whether to aggregate similar alerts
    #[serde(default)]
    pub aggregate: bool,

    /// Aggregation window
    #[serde(default, with = "humantime_serde")]
    pub aggregate_window: Option<Duration>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_yaml_config() {
        let yaml = r#"
enabled: true
log_level: info
policies:
  - name: block-dangerous-tools
    description: Block dangerous tool calls
    priority: 100
    match:
      tools:
        - "system:*"
        - "*:exec"
        - "*:delete_*"
    actions:
      - type: block
        message: "Dangerous tool blocked"
    bypass_roles:
      - admin

  - name: redact-secrets
    match:
      methods:
        - "tools/call"
    actions:
      - type: redact
        sensitive_keys:
          - password
          - token
          - secret

  - name: rate-limit-expensive
    match:
      tools:
        - "openai:*"
        - "anthropic:*"
    actions:
      - type: rate_limit
        max_requests: 10
        window: 1m
        key_type: user

  - name: alert-on-suspicious
    match:
      arguments:
        contains:
          - "DROP TABLE"
          - "DELETE FROM"
    actions:
      - type: alert
        message: "Suspicious SQL detected from {{subject}}"
        severity: high
        webhook_url: "https://slack.example.com/webhook"
"#;

        let config: InspectionConfig = serde_yaml::from_str(yaml).unwrap();

        assert!(config.enabled);
        assert_eq!(config.policies.len(), 4);

        let policy = &config.policies[0];
        assert_eq!(policy.name, "block-dangerous-tools");
        assert_eq!(policy.priority, 100);
        assert_eq!(policy.bypass_roles, vec!["admin"]);
    }

    #[test]
    fn test_match_config_parsing() {
        let config = MatchConfig {
            tools: Some(vec!["github:*".to_string(), "slack:send_*".to_string()]),
            methods: Some(vec!["tools/call".to_string()]),
            roles: Some(vec!["developer".to_string()]),
            not_roles: None,
            subjects: Some(vec!["*@example.com".to_string()]),
            arguments: None,
        };

        let conditions = config.to_conditions();
        assert_eq!(conditions.len(), 5); // 2 tools + 1 method + 1 role + 1 subject
    }

    #[test]
    fn test_action_config_conversion() {
        let block = ActionConfig::Block {
            message: Some("Blocked!".to_string()),
            error_code: Some(-32001),
        };

        let action = block.to_action();
        assert!(matches!(action, InspectionAction::Block(_)));

        let rate_limit = ActionConfig::RateLimit {
            max_requests: 100,
            window: Duration::from_secs(60),
            key_type: RateLimitKeyType::User,
        };

        let action = rate_limit.to_action();
        assert!(matches!(action, InspectionAction::RateLimit(_)));
    }
}
