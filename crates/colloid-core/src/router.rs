//! Tool routing with namespacing.

use crate::{CoreError, Result};

/// Routes tools to their respective servers.
pub struct ToolRouter;

impl ToolRouter {
    pub fn new() -> Self {
        Self
    }

    /// Parse namespaced tool name: "github:create_issue" -> ("github", "create_issue")
    pub fn parse_tool_name<'a>(&self, namespaced: &'a str) -> Result<(&'a str, &'a str)> {
        namespaced
            .split_once(':')
            .ok_or_else(|| CoreError::InvalidToolName(namespaced.to_string()))
    }

    /// Create namespaced tool name from server_id and tool_name.
    pub fn namespace_tool(&self, server_id: &str, tool_name: &str) -> String {
        format!("{}:{}", server_id, tool_name)
    }
}

impl Default for ToolRouter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_tool_name() {
        let router = ToolRouter::new();

        let (server, tool) = router.parse_tool_name("github:create_issue").unwrap();
        assert_eq!(server, "github");
        assert_eq!(tool, "create_issue");
    }

    #[test]
    fn test_parse_invalid_tool_name() {
        let router = ToolRouter::new();
        assert!(router.parse_tool_name("invalid").is_err());
    }

    #[test]
    fn test_namespace_tool() {
        let router = ToolRouter::new();
        assert_eq!(
            router.namespace_tool("github", "create_issue"),
            "github:create_issue"
        );
    }
}
