//! Input validation for MCP requests.

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::Value;

use crate::{CoreError, Result};

/// Tool name pattern: "server:tool" format
/// - Server ID: starts with letter, alphanumeric + underscore
/// - Tool name: starts with letter, alphanumeric + underscore
static TOOL_NAME_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9_]*:[a-zA-Z][a-zA-Z0-9_]*$").unwrap());

/// Validation configuration limits.
#[derive(Debug, Clone)]
pub struct ValidationConfig {
    /// Maximum JSON nesting depth (default: 10)
    pub max_depth: usize,
    /// Maximum request size in bytes (default: 1MB)
    pub max_size: usize,
    /// Minimum tool name length (default: 3)
    pub min_tool_name_length: usize,
    /// Maximum tool name length (default: 256)
    pub max_tool_name_length: usize,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            max_depth: 10,
            max_size: 1_000_000, // 1MB
            min_tool_name_length: 3,
            max_tool_name_length: 256,
        }
    }
}

/// Input validator for MCP requests.
#[derive(Debug, Clone)]
pub struct InputValidator {
    config: ValidationConfig,
}

impl InputValidator {
    pub fn new(config: ValidationConfig) -> Self {
        Self { config }
    }

    /// Validate a tool name format.
    pub fn validate_tool_name(&self, name: &str) -> Result<()> {
        // Check length
        if name.len() < self.config.min_tool_name_length {
            return Err(CoreError::ValidationError(format!(
                "Tool name too short: {} (minimum {})",
                name.len(),
                self.config.min_tool_name_length
            )));
        }

        if name.len() > self.config.max_tool_name_length {
            return Err(CoreError::ValidationError(format!(
                "Tool name too long: {} (maximum {})",
                name.len(),
                self.config.max_tool_name_length
            )));
        }

        // Check format
        if !TOOL_NAME_REGEX.is_match(name) {
            return Err(CoreError::ValidationError(format!(
                "Invalid tool name format: '{}'. Expected format: 'server:tool' (e.g., 'github:create_issue')",
                name
            )));
        }

        Ok(())
    }

    /// Validate JSON arguments.
    pub fn validate_arguments(&self, args: &Option<Value>) -> Result<()> {
        if let Some(value) = args {
            // Check depth
            let depth = json_depth(value);
            if depth > self.config.max_depth {
                return Err(CoreError::ValidationError(format!(
                    "JSON nesting too deep: {} levels (maximum {})",
                    depth, self.config.max_depth
                )));
            }

            // Check size (estimate without re-serialization)
            let size = estimate_json_size(value);
            if size > self.config.max_size {
                return Err(CoreError::ValidationError(format!(
                    "Arguments too large: ~{} bytes (maximum {} bytes)",
                    size, self.config.max_size
                )));
            }
        }

        Ok(())
    }

    /// Validate call tool parameters.
    pub fn validate_call_tool(&self, name: &str, arguments: &Option<Value>) -> Result<()> {
        self.validate_tool_name(name)?;
        self.validate_arguments(arguments)?;
        Ok(())
    }
}

impl Default for InputValidator {
    fn default() -> Self {
        Self::new(ValidationConfig::default())
    }
}

/// Estimate the serialized size of a JSON value without allocating.
///
/// Counts string bytes, key bytes, and structural overhead (braces, colons, commas, quotes).
/// This is an approximation but avoids the O(n) allocation of `serde_json::to_string`.
fn estimate_json_size(value: &Value) -> usize {
    match value {
        Value::Null => 4,        // "null"
        Value::Bool(true) => 4,  // "true"
        Value::Bool(false) => 5, // "false"
        Value::Number(n) => {
            // Estimate number length (digits + sign + decimal point)
            let s = n.to_string();
            s.len()
        }
        Value::String(s) => s.len() + 2, // quotes
        Value::Array(arr) => {
            // brackets + commas + element sizes
            2 + arr.iter().map(estimate_json_size).sum::<usize>() + arr.len().saturating_sub(1)
            // commas
        }
        Value::Object(map) => {
            // braces + commas + key sizes (with quotes and colon) + value sizes
            2 + map
                .iter()
                .map(|(k, v)| k.len() + 2 + 1 + estimate_json_size(v)) // "key":value
                .sum::<usize>()
                + map.len().saturating_sub(1) // commas
        }
    }
}

/// Calculate the maximum depth of a JSON value.
fn json_depth(value: &Value) -> usize {
    match value {
        Value::Array(arr) => 1 + arr.iter().map(json_depth).max().unwrap_or(0),
        Value::Object(obj) => 1 + obj.values().map(json_depth).max().unwrap_or(0),
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_valid_tool_name() {
        let validator = InputValidator::default();

        assert!(validator.validate_tool_name("github:create_issue").is_ok());
        assert!(validator.validate_tool_name("slack:send_message").is_ok());
        assert!(validator.validate_tool_name("db:query").is_ok());
        assert!(validator
            .validate_tool_name("server123:tool_name_456")
            .is_ok());
    }

    #[test]
    fn test_invalid_tool_name_format() {
        let validator = InputValidator::default();

        // Missing colon
        assert!(validator.validate_tool_name("github_create_issue").is_err());
        // Starting with number
        assert!(validator.validate_tool_name("123:tool").is_err());
        // Empty parts
        assert!(validator.validate_tool_name(":tool").is_err());
        assert!(validator.validate_tool_name("server:").is_err());
        // Special characters
        assert!(validator.validate_tool_name("server:tool-name").is_err());
    }

    #[test]
    fn test_tool_name_length() {
        let validator = InputValidator::default();

        // "a:b" has length 3, which equals min_tool_name_length, so it's valid
        assert!(validator.validate_tool_name("a:b").is_ok());

        // Too short (< 3)
        assert!(validator.validate_tool_name("a:").is_err()); // Invalid format anyway
        assert!(validator.validate_tool_name(":b").is_err()); // Invalid format anyway

        // Test with custom config requiring longer names
        let strict_validator = InputValidator::new(ValidationConfig {
            min_tool_name_length: 5,
            ..Default::default()
        });
        assert!(strict_validator.validate_tool_name("a:b").is_err());

        // Too long (> 256)
        let long_name = format!("{}:{}", "a".repeat(128), "b".repeat(128));
        assert!(validator.validate_tool_name(&long_name).is_err());
    }

    #[test]
    fn test_json_depth() {
        assert_eq!(json_depth(&json!(null)), 1);
        assert_eq!(json_depth(&json!(42)), 1);
        assert_eq!(json_depth(&json!("string")), 1);
        assert_eq!(json_depth(&json!([])), 1);
        assert_eq!(json_depth(&json!({})), 1);
        assert_eq!(json_depth(&json!([1, 2, 3])), 2);
        assert_eq!(json_depth(&json!({"a": 1})), 2);
        assert_eq!(json_depth(&json!({"a": {"b": 1}})), 3);
        assert_eq!(json_depth(&json!([[[[1]]]])), 5);
    }

    #[test]
    fn test_validate_arguments_depth() {
        let validator = InputValidator::new(ValidationConfig {
            max_depth: 3,
            ..Default::default()
        });

        // Valid: depth 2
        assert!(validator.validate_arguments(&Some(json!({"a": 1}))).is_ok());

        // Valid: depth 3
        assert!(validator
            .validate_arguments(&Some(json!({"a": {"b": 1}})))
            .is_ok());

        // Invalid: depth 4
        assert!(validator
            .validate_arguments(&Some(json!({"a": {"b": {"c": 1}}})))
            .is_err());
    }

    #[test]
    fn test_validate_arguments_size() {
        let validator = InputValidator::new(ValidationConfig {
            max_size: 100,
            ..Default::default()
        });

        // Valid: small
        assert!(validator
            .validate_arguments(&Some(json!({"key": "value"})))
            .is_ok());

        // Invalid: too large
        let large_value = json!({"data": "x".repeat(200)});
        assert!(validator.validate_arguments(&Some(large_value)).is_err());
    }

    #[test]
    fn test_validate_call_tool() {
        let validator = InputValidator::default();

        assert!(validator
            .validate_call_tool("github:create_issue", &Some(json!({"title": "test"})))
            .is_ok());

        assert!(validator
            .validate_call_tool("invalid", &Some(json!({})))
            .is_err());
    }

    #[test]
    fn test_estimate_json_size() {
        // Primitives
        assert_eq!(estimate_json_size(&json!(null)), 4);
        assert_eq!(estimate_json_size(&json!(true)), 4);
        assert_eq!(estimate_json_size(&json!(false)), 5);
        assert_eq!(estimate_json_size(&json!(42)), 2);
        assert_eq!(estimate_json_size(&json!("hello")), 7); // 5 + 2 quotes

        // Object: {"a":1} = 7 chars (2 braces + 1 key + 2 quotes + 1 colon + 1 digit)
        let obj = json!({"a": 1});
        let estimated = estimate_json_size(&obj);
        let actual = serde_json::to_string(&obj).unwrap().len();
        // Estimate should be within 20% of actual
        assert!(
            (estimated as f64 - actual as f64).abs() / actual as f64 <= 0.2,
            "estimated={}, actual={}",
            estimated,
            actual
        );
    }
}
