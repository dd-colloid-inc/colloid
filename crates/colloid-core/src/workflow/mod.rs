//! Workflow engine for chaining tool calls.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

use crate::CoreError;

/// A workflow definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    /// Workflow name.
    pub name: String,
    /// Description.
    #[serde(default)]
    pub description: Option<String>,
    /// Workflow steps.
    pub steps: Vec<WorkflowStep>,
    /// Output mappings.
    #[serde(default)]
    pub outputs: HashMap<String, String>,
}

/// A single step in a workflow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowStep {
    /// Step identifier.
    pub id: String,
    /// Tool to call (namespaced: server:tool).
    pub tool: String,
    /// Input mappings with variable interpolation.
    #[serde(default)]
    pub inputs: HashMap<String, Value>,
    /// Steps this depends on.
    #[serde(default)]
    pub depends_on: Vec<String>,
    /// Condition for execution (optional).
    #[serde(default)]
    pub condition: Option<String>,
}

/// Result of a workflow step.
#[derive(Debug, Clone, Serialize)]
pub struct StepResult {
    pub step_id: String,
    pub success: bool,
    pub result: Option<Value>,
    pub error: Option<String>,
}

/// Workflow execution context.
#[derive(Debug, Default)]
pub struct WorkflowContext {
    /// Input variables.
    pub input: Value,
    /// Results from completed steps.
    pub steps: HashMap<String, Value>,
}

impl WorkflowContext {
    /// Create new context with input.
    pub fn new(input: Value) -> Self {
        Self {
            input,
            steps: HashMap::new(),
        }
    }

    /// Maximum number of interpolation iterations to prevent infinite loops.
    const MAX_INTERPOLATIONS: usize = 100;

    /// Interpolate variables in a string.
    /// Supports: {{ input.field }}, {{ steps.step_id.field }}
    pub fn interpolate(&self, template: &str) -> String {
        let mut result = template.to_string();
        let mut iterations = 0;

        // Simple interpolation - replace {{ var }} patterns
        while let Some(start) = result.find("{{") {
            if iterations >= Self::MAX_INTERPOLATIONS {
                tracing::warn!(
                    template = %template,
                    "Interpolation iteration limit reached, possible recursive template"
                );
                break;
            }
            if let Some(end) = result[start..].find("}}") {
                let var = result[start + 2..start + end].trim();
                let value = self.resolve_var(var);
                result = format!(
                    "{}{}{}",
                    &result[..start],
                    value,
                    &result[start + end + 2..]
                );
            } else {
                break;
            }
            iterations += 1;
        }
        result
    }

    /// Interpolate variables in a JSON value.
    pub fn interpolate_value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => {
                let interpolated = self.interpolate(s);
                // Try to parse as JSON, fallback to string
                serde_json::from_str(&interpolated).unwrap_or(Value::String(interpolated))
            }
            Value::Object(map) => {
                let new_map: serde_json::Map<String, Value> = map
                    .iter()
                    .map(|(k, v)| (k.clone(), self.interpolate_value(v)))
                    .collect();
                Value::Object(new_map)
            }
            Value::Array(arr) => {
                Value::Array(arr.iter().map(|v| self.interpolate_value(v)).collect())
            }
            other => other.clone(),
        }
    }

    fn resolve_var(&self, var: &str) -> String {
        let parts: Vec<&str> = var.split('.').collect();
        if parts.is_empty() {
            return String::new();
        }

        let value = match parts[0] {
            "input" => self.get_nested(&self.input, &parts[1..]),
            "steps" if parts.len() > 1 => {
                if let Some(step_result) = self.steps.get(parts[1]) {
                    self.get_nested(step_result, &parts[2..])
                } else {
                    None
                }
            }
            _ => None,
        };

        value
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    }

    fn get_nested(&self, value: &Value, path: &[&str]) -> Option<Value> {
        let mut current = value;
        for key in path {
            current = current.get(*key)?;
        }
        Some(current.clone())
    }

    /// Record step result.
    pub fn record_step(&mut self, step_id: &str, result: Value) {
        self.steps.insert(step_id.to_string(), result);
    }
}

/// Get execution order respecting dependencies.
///
/// Returns an error if circular or missing dependencies are detected.
pub fn execution_order(steps: &[WorkflowStep]) -> crate::Result<Vec<Vec<&WorkflowStep>>> {
    // Collect all known step IDs for missing-dependency detection
    let known_ids: std::collections::HashSet<&str> = steps.iter().map(|s| s.id.as_str()).collect();

    // Check for references to unknown steps
    for step in steps {
        for dep in &step.depends_on {
            if !known_ids.contains(dep.as_str()) {
                return Err(CoreError::WorkflowError(format!(
                    "Step '{}' depends on unknown step '{}'",
                    step.id, dep
                )));
            }
        }
    }

    let mut result = Vec::new();
    let mut completed: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut remaining: Vec<&WorkflowStep> = steps.iter().collect();

    while !remaining.is_empty() {
        let mut batch = Vec::new();
        let mut next_remaining = Vec::new();

        for step in remaining {
            let deps_met = step
                .depends_on
                .iter()
                .all(|d| completed.contains(d.as_str()));
            if deps_met {
                batch.push(step);
            } else {
                next_remaining.push(step);
            }
        }

        if batch.is_empty() && !next_remaining.is_empty() {
            let stuck: Vec<&str> = next_remaining.iter().map(|s| s.id.as_str()).collect();
            return Err(CoreError::WorkflowError(format!(
                "Circular dependency detected among steps: {}",
                stuck.join(", ")
            )));
        }

        for step in &batch {
            completed.insert(&step.id);
        }

        if !batch.is_empty() {
            result.push(batch);
        }
        remaining = next_remaining;
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_interpolate_input() {
        let ctx = WorkflowContext::new(json!({"name": "test", "count": 42}));
        assert_eq!(ctx.interpolate("Hello {{ input.name }}"), "Hello test");
        assert_eq!(ctx.interpolate("Count: {{ input.count }}"), "Count: 42");
    }

    #[test]
    fn test_interpolate_steps() {
        let mut ctx = WorkflowContext::new(json!({}));
        ctx.record_step("step1", json!({"url": "http://example.com"}));
        assert_eq!(
            ctx.interpolate("URL: {{ steps.step1.url }}"),
            "URL: http://example.com"
        );
    }

    #[test]
    fn test_execution_order() {
        let steps = vec![
            WorkflowStep {
                id: "a".to_string(),
                tool: "t:a".to_string(),
                inputs: HashMap::new(),
                depends_on: vec![],
                condition: None,
            },
            WorkflowStep {
                id: "b".to_string(),
                tool: "t:b".to_string(),
                inputs: HashMap::new(),
                depends_on: vec!["a".to_string()],
                condition: None,
            },
            WorkflowStep {
                id: "c".to_string(),
                tool: "t:c".to_string(),
                inputs: HashMap::new(),
                depends_on: vec![],
                condition: None,
            },
        ];

        let order = execution_order(&steps).unwrap();
        assert_eq!(order.len(), 2);
        // First batch: a and c (no deps)
        assert_eq!(order[0].len(), 2);
        // Second batch: b (depends on a)
        assert_eq!(order[1].len(), 1);
        assert_eq!(order[1][0].id, "b");
    }

    #[test]
    fn test_execution_order_circular_dependency() {
        let steps = vec![
            WorkflowStep {
                id: "a".to_string(),
                tool: "t:a".to_string(),
                inputs: HashMap::new(),
                depends_on: vec!["b".to_string()],
                condition: None,
            },
            WorkflowStep {
                id: "b".to_string(),
                tool: "t:b".to_string(),
                inputs: HashMap::new(),
                depends_on: vec!["a".to_string()],
                condition: None,
            },
        ];

        let result = execution_order(&steps);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Circular dependency"));
    }

    #[test]
    fn test_execution_order_missing_dependency() {
        let steps = vec![WorkflowStep {
            id: "a".to_string(),
            tool: "t:a".to_string(),
            inputs: HashMap::new(),
            depends_on: vec!["nonexistent".to_string()],
            condition: None,
        }];

        let result = execution_order(&steps);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("unknown step"));
    }

    #[test]
    fn test_interpolate_iteration_limit() {
        // A resolved variable that doesn't produce new {{ }} patterns won't loop
        let ctx = WorkflowContext::new(json!({"name": "test"}));
        // Template with many separate placeholders still works within limit
        let mut template = String::new();
        for _ in 0..50 {
            template.push_str("{{ input.name }} ");
        }
        let result = ctx.interpolate(&template);
        assert!(result.contains("test"));
    }
}
