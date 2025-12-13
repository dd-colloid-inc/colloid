//! RBAC engine for permission checking.

use std::collections::HashMap;

/// Permission definition.
#[derive(Debug, Clone)]
pub struct Permission {
    pub resource: String,
    pub actions: Vec<String>,
}

/// Role with permissions.
#[derive(Debug, Clone)]
pub struct Role {
    pub name: String,
    pub permissions: Vec<Permission>,
}

/// RBAC engine for checking permissions.
pub struct RbacEngine {
    roles: HashMap<String, Role>,
}

impl RbacEngine {
    pub fn new() -> Self {
        Self {
            roles: HashMap::new(),
        }
    }

    /// Add a role.
    pub fn add_role(&mut self, role: Role) {
        self.roles.insert(role.name.clone(), role);
    }

    /// Check if roles have permission for resource and action.
    pub fn check(&self, user_roles: &[String], resource: &str, action: &str) -> bool {
        for role_name in user_roles {
            if let Some(role) = self.roles.get(role_name) {
                for perm in &role.permissions {
                    if self.matches_resource(&perm.resource, resource)
                        && self.matches_action(&perm.actions, action)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Check if user can execute a tool.
    pub fn can_execute_tool(&self, user_roles: &[String], tool_name: &str) -> bool {
        let resource = format!("tool:{}", tool_name);
        self.check(user_roles, &resource, "execute")
    }

    fn matches_resource(&self, pattern: &str, resource: &str) -> bool {
        if pattern == "*" {
            return true;
        }
        if let Some(prefix) = pattern.strip_suffix('*') {
            return resource.starts_with(prefix);
        }
        pattern == resource
    }

    fn matches_action(&self, allowed: &[String], action: &str) -> bool {
        allowed.iter().any(|a| a == "*" || a == action)
    }
}

impl Default for RbacEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rbac_admin_access() {
        let mut engine = RbacEngine::new();
        engine.add_role(Role {
            name: "admin".to_string(),
            permissions: vec![Permission {
                resource: "*".to_string(),
                actions: vec!["*".to_string()],
            }],
        });

        assert!(engine.can_execute_tool(&["admin".to_string()], "github:create_issue"));
    }

    #[test]
    fn test_rbac_restricted_access() {
        let mut engine = RbacEngine::new();
        engine.add_role(Role {
            name: "github-only".to_string(),
            permissions: vec![Permission {
                resource: "tool:github:*".to_string(),
                actions: vec!["execute".to_string()],
            }],
        });

        assert!(engine.can_execute_tool(&["github-only".to_string()], "github:create_issue"));
        assert!(!engine.can_execute_tool(&["github-only".to_string()], "slack:send_message"));
    }
}
