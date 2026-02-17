//! Pattern matching for MCP call inspection.
//!
//! Provides flexible matching capabilities for tools, methods, arguments, and roles.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Trait for matching patterns against values.
pub trait PatternMatcher: Send + Sync {
    /// Check if the pattern matches the given value.
    fn matches(&self, value: &str) -> bool;

    /// Get the pattern string for logging.
    fn pattern(&self) -> &str;
}

/// Glob-style pattern matcher.
///
/// Supports:
/// - `*` matches any sequence of characters
/// - `?` matches a single character
/// - Exact match if no wildcards
#[derive(Debug, Clone)]
pub struct GlobMatcher {
    pattern: String,
    regex: Regex,
}

impl GlobMatcher {
    pub fn new(pattern: &str) -> Result<Self, regex::Error> {
        let regex_pattern = Self::glob_to_regex(pattern);
        let regex = Regex::new(&regex_pattern)?;
        Ok(Self {
            pattern: pattern.to_string(),
            regex,
        })
    }

    fn glob_to_regex(glob: &str) -> String {
        let mut regex = String::from("^");
        for ch in glob.chars() {
            match ch {
                '*' => regex.push_str(".*"),
                '?' => regex.push('.'),
                '.' | '+' | '(' | ')' | '[' | ']' | '{' | '}' | '^' | '$' | '|' | '\\' => {
                    regex.push('\\');
                    regex.push(ch);
                }
                _ => regex.push(ch),
            }
        }
        regex.push('$');
        regex
    }
}

impl PatternMatcher for GlobMatcher {
    fn matches(&self, value: &str) -> bool {
        self.regex.is_match(value)
    }

    fn pattern(&self) -> &str {
        &self.pattern
    }
}

/// Regex pattern matcher.
#[derive(Debug, Clone)]
pub struct RegexMatcher {
    pattern: String,
    regex: Regex,
}

impl RegexMatcher {
    pub fn new(pattern: &str) -> Result<Self, regex::Error> {
        let regex = Regex::new(pattern)?;
        Ok(Self {
            pattern: pattern.to_string(),
            regex,
        })
    }
}

impl PatternMatcher for RegexMatcher {
    fn matches(&self, value: &str) -> bool {
        self.regex.is_match(value)
    }

    fn pattern(&self) -> &str {
        &self.pattern
    }
}

/// Tool name matcher with server:tool format support.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolMatcher {
    /// Match exact tool name
    Exact { name: String },
    /// Match tool name with glob pattern (e.g., "github:*", "*:delete_*")
    Glob {
        pattern: String,
        /// Pre-compiled regex (populated on first use, skipped by serde)
        #[serde(skip)]
        compiled: Option<regex::Regex>,
    },
    /// Match tool name with regex
    Regex {
        pattern: String,
        /// Pre-compiled regex (populated on first use, skipped by serde)
        #[serde(skip)]
        compiled: Option<regex::Regex>,
    },
    /// Match any tool from specific server
    Server { server_id: String },
    /// Match specific tools from any server
    Tool {
        tool_name: String,
        /// Pre-computed ":name" suffix for matching
        #[serde(skip)]
        suffix: Option<String>,
    },
    /// Match any of the given tools
    AnyOf { tools: Vec<String> },
    /// Match all tools
    All,
}

impl ToolMatcher {
    /// Create an exact match.
    pub fn exact(name: impl Into<String>) -> Self {
        Self::Exact { name: name.into() }
    }

    /// Create a glob pattern match (pre-compiles the regex).
    pub fn glob(pattern: impl Into<String>) -> Self {
        let pattern = pattern.into();
        let compiled = GlobMatcher::new(&pattern).ok().map(|m| m.regex);
        Self::Glob { pattern, compiled }
    }

    /// Create a regex match (pre-compiles the regex).
    pub fn regex(pattern: impl Into<String>) -> Self {
        let pattern = pattern.into();
        let compiled = Regex::new(&pattern).ok();
        Self::Regex { pattern, compiled }
    }

    /// Match all tools from a server.
    pub fn server(server_id: impl Into<String>) -> Self {
        Self::Server {
            server_id: server_id.into(),
        }
    }

    /// Match a specific tool from any server.
    pub fn tool(tool_name: impl Into<String>) -> Self {
        let tool_name = tool_name.into();
        let suffix = Some(format!(":{}", tool_name));
        Self::Tool { tool_name, suffix }
    }

    /// Match any of the given tools.
    pub fn any_of(tools: Vec<String>) -> Self {
        Self::AnyOf { tools }
    }

    /// Match all tools.
    pub fn all() -> Self {
        Self::All
    }

    /// Ensure compiled regex fields are populated (for deserialized instances).
    pub fn ensure_compiled(&mut self) {
        match self {
            Self::Glob {
                pattern, compiled, ..
            } if compiled.is_none() => {
                *compiled = GlobMatcher::new(pattern).ok().map(|m| m.regex);
            }
            Self::Regex {
                pattern, compiled, ..
            } if compiled.is_none() => {
                *compiled = Regex::new(pattern).ok();
            }
            Self::Tool {
                tool_name, suffix, ..
            } if suffix.is_none() => {
                *suffix = Some(format!(":{}", tool_name));
            }
            _ => {}
        }
    }

    /// Check if this matcher matches the given tool name.
    pub fn matches(&self, tool_name: &str) -> bool {
        match self {
            Self::Exact { name } => tool_name == name,
            Self::Glob {
                compiled, pattern, ..
            } => {
                if let Some(re) = compiled {
                    re.is_match(tool_name)
                } else {
                    // Fallback for deserialized instances not yet compiled
                    GlobMatcher::new(pattern)
                        .map(|m| m.matches(tool_name))
                        .unwrap_or(false)
                }
            }
            Self::Regex {
                compiled, pattern, ..
            } => {
                if let Some(re) = compiled {
                    re.is_match(tool_name)
                } else {
                    RegexMatcher::new(pattern)
                        .map(|m| m.matches(tool_name))
                        .unwrap_or(false)
                }
            }
            Self::Server { server_id } => {
                tool_name.starts_with(server_id)
                    && tool_name.as_bytes().get(server_id.len()) == Some(&b':')
            }
            Self::Tool {
                suffix,
                tool_name: name,
                ..
            } => {
                if let Some(suf) = suffix {
                    tool_name.ends_with(suf.as_str())
                } else {
                    tool_name.ends_with(&format!(":{}", name))
                }
            }
            Self::AnyOf { tools } => tools.iter().any(|t| tool_name == t),
            Self::All => true,
        }
    }
}

/// Method matcher for JSON-RPC methods.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MethodMatcher {
    /// Match exact method name
    Exact { method: String },
    /// Match any of the given methods
    AnyOf { methods: Vec<String> },
    /// Match methods with prefix (e.g., "tools/")
    Prefix { prefix: String },
    /// Match all methods
    All,
}

impl MethodMatcher {
    pub fn exact(method: impl Into<String>) -> Self {
        Self::Exact {
            method: method.into(),
        }
    }

    pub fn any_of(methods: Vec<String>) -> Self {
        Self::AnyOf { methods }
    }

    pub fn prefix(prefix: impl Into<String>) -> Self {
        Self::Prefix {
            prefix: prefix.into(),
        }
    }

    pub fn all() -> Self {
        Self::All
    }

    /// Check if this matcher matches the given method.
    pub fn matches(&self, method: &str) -> bool {
        match self {
            Self::Exact { method: m } => method == m,
            Self::AnyOf { methods } => methods.iter().any(|m| method == m),
            Self::Prefix { prefix } => method.starts_with(prefix),
            Self::All => true,
        }
    }
}

/// Role matcher for access control.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoleMatcher {
    /// Match if user has this exact role
    HasRole { role: String },
    /// Match if user has any of these roles
    HasAnyRole { roles: Vec<String> },
    /// Match if user has all of these roles
    HasAllRoles { roles: Vec<String> },
    /// Match if user does NOT have this role
    NotRole { role: String },
    /// Match any user
    Any,
}

impl RoleMatcher {
    pub fn has_role(role: impl Into<String>) -> Self {
        Self::HasRole { role: role.into() }
    }

    pub fn has_any_role(roles: Vec<String>) -> Self {
        Self::HasAnyRole { roles }
    }

    pub fn has_all_roles(roles: Vec<String>) -> Self {
        Self::HasAllRoles { roles }
    }

    pub fn not_role(role: impl Into<String>) -> Self {
        Self::NotRole { role: role.into() }
    }

    pub fn any() -> Self {
        Self::Any
    }

    /// Check if this matcher matches the given roles.
    ///
    /// Uses linear search which is faster than HashSet for typical role counts (<10).
    pub fn matches(&self, user_roles: &[String]) -> bool {
        match self {
            Self::HasRole { role } => user_roles.iter().any(|r| r == role),
            Self::HasAnyRole { roles } => roles.iter().any(|r| user_roles.iter().any(|ur| ur == r)),
            Self::HasAllRoles { roles } => {
                roles.iter().all(|r| user_roles.iter().any(|ur| ur == r))
            }
            Self::NotRole { role } => !user_roles.iter().any(|r| r == role),
            Self::Any => true,
        }
    }
}

/// Argument matcher for inspecting tool call arguments.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ArgumentMatcher {
    /// Match if argument exists at JSON path
    PathExists { path: String },
    /// Match if argument at path equals value
    PathEquals { path: String, value: Value },
    /// Match if argument at path contains string
    PathContains { path: String, substring: String },
    /// Match if argument at path matches regex
    PathMatches {
        path: String,
        pattern: String,
        #[serde(skip)]
        compiled: Option<regex::Regex>,
    },
    /// Match if any argument contains string
    ContainsString { substring: String },
    /// Match if arguments size exceeds limit
    SizeExceeds { max_bytes: usize },
    /// Match all arguments
    All,
}

impl ArgumentMatcher {
    pub fn path_exists(path: impl Into<String>) -> Self {
        Self::PathExists { path: path.into() }
    }

    pub fn path_equals(path: impl Into<String>, value: Value) -> Self {
        Self::PathEquals {
            path: path.into(),
            value,
        }
    }

    pub fn path_contains(path: impl Into<String>, substring: impl Into<String>) -> Self {
        Self::PathContains {
            path: path.into(),
            substring: substring.into(),
        }
    }

    pub fn path_matches(path: impl Into<String>, pattern: impl Into<String>) -> Self {
        let pattern = pattern.into();
        let compiled = Regex::new(&pattern).ok();
        Self::PathMatches {
            path: path.into(),
            pattern,
            compiled,
        }
    }

    pub fn contains_string(substring: impl Into<String>) -> Self {
        Self::ContainsString {
            substring: substring.into(),
        }
    }

    pub fn size_exceeds(max_bytes: usize) -> Self {
        Self::SizeExceeds { max_bytes }
    }

    pub fn all() -> Self {
        Self::All
    }

    /// Check if this matcher matches the given arguments.
    pub fn matches(&self, args: &Value) -> bool {
        match self {
            Self::PathExists { path } => Self::get_path(args, path).is_some(),
            Self::PathEquals { path, value } => Self::get_path(args, path)
                .map(|v| v == value)
                .unwrap_or(false),
            Self::PathContains { path, substring } => Self::get_path(args, path)
                .and_then(|v| v.as_str())
                .map(|s| s.contains(substring))
                .unwrap_or(false),
            Self::PathMatches {
                path,
                compiled,
                pattern,
                ..
            } => {
                if let Some(value) = Self::get_path(args, path).and_then(|v| v.as_str()) {
                    if let Some(re) = compiled {
                        re.is_match(value)
                    } else {
                        RegexMatcher::new(pattern)
                            .map(|m| m.matches(value))
                            .unwrap_or(false)
                    }
                } else {
                    false
                }
            }
            Self::ContainsString { substring } => {
                let json_str = serde_json::to_string(args).unwrap_or_default();
                json_str.contains(substring)
            }
            Self::SizeExceeds { max_bytes } => {
                let json_str = serde_json::to_string(args).unwrap_or_default();
                json_str.len() > *max_bytes
            }
            Self::All => true,
        }
    }

    /// Get value at JSON path (simple dot notation: "foo.bar.baz")
    fn get_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
        let mut current = value;
        for key in path.split('.') {
            match current {
                Value::Object(map) => {
                    current = map.get(key)?;
                }
                Value::Array(arr) => {
                    let index: usize = key.parse().ok()?;
                    current = arr.get(index)?;
                }
                _ => return None,
            }
        }
        Some(current)
    }
}

/// Subject matcher for user identity.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SubjectMatcher {
    /// Match exact subject
    Exact { subject: String },
    /// Match subject with glob pattern
    Glob {
        pattern: String,
        #[serde(skip)]
        compiled: Option<regex::Regex>,
    },
    /// Match subject domain (e.g., "@example.com")
    Domain { domain: String },
    /// Match any of the given subjects
    AnyOf { subjects: Vec<String> },
    /// Match all subjects
    All,
}

impl SubjectMatcher {
    pub fn exact(subject: impl Into<String>) -> Self {
        Self::Exact {
            subject: subject.into(),
        }
    }

    pub fn glob(pattern: impl Into<String>) -> Self {
        let pattern = pattern.into();
        let compiled = GlobMatcher::new(&pattern).ok().map(|m| m.regex);
        Self::Glob { pattern, compiled }
    }

    pub fn domain(domain: impl Into<String>) -> Self {
        Self::Domain {
            domain: domain.into(),
        }
    }

    pub fn any_of(subjects: Vec<String>) -> Self {
        Self::AnyOf { subjects }
    }

    pub fn all() -> Self {
        Self::All
    }

    /// Ensure compiled regex fields are populated (for deserialized instances).
    pub fn ensure_compiled(&mut self) {
        if let Self::Glob {
            pattern, compiled, ..
        } = self
        {
            if compiled.is_none() {
                *compiled = GlobMatcher::new(pattern).ok().map(|m| m.regex);
            }
        }
    }

    /// Check if this matcher matches the given subject.
    pub fn matches(&self, subject: &str) -> bool {
        match self {
            Self::Exact { subject: s } => subject == s,
            Self::Glob {
                compiled, pattern, ..
            } => {
                if let Some(re) = compiled {
                    re.is_match(subject)
                } else {
                    GlobMatcher::new(pattern)
                        .map(|m| m.matches(subject))
                        .unwrap_or(false)
                }
            }
            Self::Domain { domain } => subject.ends_with(domain),
            Self::AnyOf { subjects } => subjects.iter().any(|s| subject == s),
            Self::All => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_glob_matcher() {
        let matcher = GlobMatcher::new("github:*").unwrap();
        assert!(matcher.matches("github:create_issue"));
        assert!(matcher.matches("github:list_repos"));
        assert!(!matcher.matches("slack:send_message"));

        let matcher = GlobMatcher::new("*:delete_*").unwrap();
        assert!(matcher.matches("github:delete_repo"));
        assert!(matcher.matches("slack:delete_message"));
        assert!(!matcher.matches("github:create_issue"));

        let matcher = GlobMatcher::new("db:query").unwrap();
        assert!(matcher.matches("db:query"));
        assert!(!matcher.matches("db:query_users"));
    }

    #[test]
    fn test_tool_matcher_exact() {
        let matcher = ToolMatcher::exact("github:create_issue");
        assert!(matcher.matches("github:create_issue"));
        assert!(!matcher.matches("github:list_issues"));
    }

    #[test]
    fn test_tool_matcher_glob() {
        let matcher = ToolMatcher::glob("github:*");
        assert!(matcher.matches("github:create_issue"));
        assert!(matcher.matches("github:list_repos"));
        assert!(!matcher.matches("slack:send"));
    }

    #[test]
    fn test_tool_matcher_server() {
        let matcher = ToolMatcher::server("github");
        assert!(matcher.matches("github:create_issue"));
        assert!(matcher.matches("github:list_repos"));
        assert!(!matcher.matches("slack:send"));
        assert!(!matcher.matches("github_enterprise:create")); // Must have colon after server_id
    }

    #[test]
    fn test_tool_matcher_tool() {
        let matcher = ToolMatcher::tool("delete");
        assert!(matcher.matches("github:delete"));
        assert!(matcher.matches("slack:delete"));
        assert!(!matcher.matches("github:delete_repo")); // Must match exactly after colon
    }

    #[test]
    fn test_method_matcher() {
        let matcher = MethodMatcher::prefix("tools/");
        assert!(matcher.matches("tools/call"));
        assert!(matcher.matches("tools/list"));
        assert!(!matcher.matches("resources/list"));

        let matcher =
            MethodMatcher::any_of(vec!["tools/call".to_string(), "tools/list".to_string()]);
        assert!(matcher.matches("tools/call"));
        assert!(matcher.matches("tools/list"));
        assert!(!matcher.matches("resources/list"));
    }

    #[test]
    fn test_role_matcher() {
        let roles = vec!["admin".to_string(), "developer".to_string()];

        let matcher = RoleMatcher::has_role("admin");
        assert!(matcher.matches(&roles));

        let matcher = RoleMatcher::has_role("viewer");
        assert!(!matcher.matches(&roles));

        let matcher = RoleMatcher::has_any_role(vec!["viewer".to_string(), "admin".to_string()]);
        assert!(matcher.matches(&roles));

        let matcher =
            RoleMatcher::has_all_roles(vec!["admin".to_string(), "developer".to_string()]);
        assert!(matcher.matches(&roles));

        let matcher = RoleMatcher::has_all_roles(vec!["admin".to_string(), "viewer".to_string()]);
        assert!(!matcher.matches(&roles));

        let matcher = RoleMatcher::not_role("viewer");
        assert!(matcher.matches(&roles));
    }

    #[test]
    fn test_argument_matcher_path() {
        let args = json!({
            "repo": "owner/repo",
            "options": {
                "draft": true,
                "labels": ["bug", "urgent"]
            }
        });

        let matcher = ArgumentMatcher::path_exists("repo");
        assert!(matcher.matches(&args));

        let matcher = ArgumentMatcher::path_exists("nonexistent");
        assert!(!matcher.matches(&args));

        let matcher = ArgumentMatcher::path_exists("options.draft");
        assert!(matcher.matches(&args));

        let matcher = ArgumentMatcher::path_equals("options.draft", json!(true));
        assert!(matcher.matches(&args));

        let matcher = ArgumentMatcher::path_contains("repo", "owner");
        assert!(matcher.matches(&args));
    }

    #[test]
    fn test_argument_matcher_contains() {
        let args = json!({
            "query": "SELECT * FROM users WHERE password = 'secret'"
        });

        let matcher = ArgumentMatcher::contains_string("password");
        assert!(matcher.matches(&args));

        let matcher = ArgumentMatcher::contains_string("DELETE");
        assert!(!matcher.matches(&args));
    }

    #[test]
    fn test_argument_matcher_size() {
        let small_args = json!({"key": "value"});
        let large_args = json!({"data": "x".repeat(10000)});

        let matcher = ArgumentMatcher::size_exceeds(100);
        assert!(!matcher.matches(&small_args));
        assert!(matcher.matches(&large_args));
    }

    #[test]
    fn test_subject_matcher() {
        let matcher = SubjectMatcher::domain("@example.com");
        assert!(matcher.matches("user@example.com"));
        assert!(matcher.matches("admin@example.com"));
        assert!(!matcher.matches("user@other.com"));

        let matcher = SubjectMatcher::glob("*@example.com");
        assert!(matcher.matches("user@example.com"));
        assert!(!matcher.matches("user@other.com"));
    }
}
