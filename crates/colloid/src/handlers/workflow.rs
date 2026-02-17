//! Workflow execution handler.

use colloid_admin::Identity;
use colloid_core::{
    error_codes, execution_order, JsonRpcError, JsonRpcRequest, JsonRpcResponse, Workflow,
    WorkflowContext,
};
use std::sync::atomic::{AtomicI64, Ordering};

/// Monotonic counter for generating unique JSON-RPC request IDs to backend servers.
static NEXT_REQUEST_ID: AtomicI64 = AtomicI64::new(1);
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::AppState;

/// Workflow registry for storing workflow definitions.
#[derive(Default)]
pub struct WorkflowRegistry {
    workflows: DashMap<String, Workflow>,
}

impl WorkflowRegistry {
    /// Create a new workflow registry.
    pub fn new() -> Self {
        Self {
            workflows: DashMap::new(),
        }
    }

    /// Register a workflow.
    pub fn register(&self, workflow: Workflow) {
        self.workflows.insert(workflow.name.clone(), workflow);
    }

    /// Get a workflow by name.
    pub fn get(&self, name: &str) -> Option<Workflow> {
        self.workflows.get(name).map(|w| w.clone())
    }

    /// List all workflow names.
    pub fn list(&self) -> Vec<String> {
        self.workflows.iter().map(|w| w.key().clone()).collect()
    }

    /// Remove a workflow.
    pub fn remove(&self, name: &str) -> Option<Workflow> {
        self.workflows.remove(name).map(|(_, w)| w)
    }
}

/// Parameters for workflows/execute method.
#[derive(Debug, Clone, Deserialize)]
pub struct ExecuteWorkflowParams {
    /// Name of the workflow to execute.
    pub name: String,
    /// Input arguments for the workflow.
    #[serde(default)]
    pub input: Value,
}

/// Parameters for workflows/list method.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListWorkflowsParams {
    /// Optional cursor for pagination (reserved for future use).
    #[serde(default)]
    #[allow(dead_code)]
    cursor: Option<String>,
}

/// Result of workflows/list method.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListWorkflowsResult {
    /// List of workflows.
    pub workflows: Vec<WorkflowInfo>,
    /// Next cursor for pagination.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub next_cursor: Option<String>,
}

/// Workflow information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowInfo {
    /// Workflow name.
    pub name: String,
    /// Workflow description.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub description: Option<String>,
    /// Number of steps.
    pub step_count: usize,
}

/// Result of workflows/execute method.
#[derive(Debug, Clone, Serialize)]
pub struct ExecuteWorkflowResult {
    /// Whether execution was successful.
    pub success: bool,
    /// Output from the workflow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    /// Step results for debugging.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<StepExecutionResult>>,
    /// Error message if failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Result of a single step execution.
#[derive(Debug, Clone, Serialize)]
pub struct StepExecutionResult {
    /// Step ID.
    pub id: String,
    /// Whether step succeeded.
    pub success: bool,
    /// Duration in milliseconds.
    pub duration_ms: u64,
}

/// Handle workflows/list method.
pub fn handle_workflows_list(
    workflows: &WorkflowRegistry,
    request: &JsonRpcRequest,
) -> JsonRpcResponse {
    // Parse params (optional, for pagination support)
    let _params: ListWorkflowsParams = request
        .params
        .as_ref()
        .and_then(|p| serde_json::from_value(p.clone()).ok())
        .unwrap_or_default();

    // Note: Pagination support reserved for future use via _params.cursor

    let workflow_list: Vec<WorkflowInfo> = workflows
        .list()
        .iter()
        .filter_map(|name| {
            workflows.get(name).map(|w| WorkflowInfo {
                name: w.name.clone(),
                description: w.description.clone(),
                step_count: w.steps.len(),
            })
        })
        .collect();

    let result = serde_json::to_value(ListWorkflowsResult {
        workflows: workflow_list,
        next_cursor: None,
    })
    .unwrap_or_else(|_| serde_json::json!({"workflows": [], "next_cursor": null}));

    JsonRpcResponse::success(request.id.clone(), result)
}

/// Handle workflows/execute method.
#[tracing::instrument(
    skip(state, workflows, request),
    fields(
        workflow.name = tracing::field::Empty,
        workflow.steps = tracing::field::Empty,
    )
)]
pub async fn handle_workflows_execute(
    state: &AppState,
    workflows: &WorkflowRegistry,
    identity: &Identity,
    request: &JsonRpcRequest,
) -> JsonRpcResponse {
    // Parse params
    let params: ExecuteWorkflowParams = match request
        .params
        .as_ref()
        .and_then(|p| serde_json::from_value(p.clone()).ok())
    {
        Some(p) => p,
        None => {
            return JsonRpcResponse::error(
                request.id.clone(),
                JsonRpcError::new(error_codes::INVALID_PARAMS, "Missing or invalid params"),
            )
        }
    };

    // Record workflow name in span
    tracing::Span::current().record("workflow.name", &params.name);

    // Get workflow definition
    let workflow = match workflows.get(&params.name) {
        Some(w) => w,
        None => {
            return JsonRpcResponse::error(
                request.id.clone(),
                JsonRpcError::new(
                    error_codes::METHOD_NOT_FOUND,
                    format!("Workflow not found: {}", params.name),
                ),
            )
        }
    };

    tracing::Span::current().record("workflow.steps", workflow.steps.len());

    // Create execution context
    let mut ctx = WorkflowContext::new(params.input);
    let mut step_results = Vec::new();
    let mut workflow_error: Option<String> = None;

    // Get execution order (batches of steps that can run in parallel)
    let execution_batches = match execution_order(&workflow.steps) {
        Ok(batches) => batches,
        Err(e) => {
            return JsonRpcResponse::error(
                request.id.clone(),
                JsonRpcError::new(
                    error_codes::INVALID_PARAMS,
                    format!("Invalid workflow definition: {}", e),
                ),
            )
        }
    };

    for batch in execution_batches {
        // Execute batch (could be parallelized with tokio::join_all)
        for step in batch {
            let start = std::time::Instant::now();

            // Check condition if present
            if let Some(ref condition) = step.condition {
                let condition_result = ctx.interpolate(condition);
                if condition_result != "true" && condition_result != "1" {
                    tracing::debug!(step_id = %step.id, "Skipping step due to condition");
                    continue;
                }
            }

            // Interpolate inputs
            let interpolated_inputs =
                ctx.interpolate_value(&serde_json::to_value(&step.inputs).unwrap_or_default());

            // Build tool call request
            let tool_request = JsonRpcRequest::new(
                NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed),
                "tools/call",
            )
            .with_params(serde_json::json!({
                "name": step.tool,
                "arguments": interpolated_inputs
            }));

            // Execute tool call through the existing handler
            let tool_response = super::mcp::handle_tools_call(state, identity, &tool_request).await;

            let duration_ms = start.elapsed().as_millis() as u64;
            let success = tool_response.error.is_none();

            step_results.push(StepExecutionResult {
                id: step.id.clone(),
                success,
                duration_ms,
            });

            if success {
                // Record result in context for subsequent steps
                if let Some(result) = tool_response.result {
                    ctx.record_step(&step.id, result);
                }
            } else {
                // Handle error
                if let Some(error) = tool_response.error {
                    workflow_error = Some(format!("Step '{}' failed: {}", step.id, error.message));
                    tracing::error!(
                        step_id = %step.id,
                        error = %error.message,
                        "Workflow step failed"
                    );
                    break;
                }
            }
        }

        // Stop if we hit an error
        if workflow_error.is_some() {
            break;
        }
    }

    // Build output from workflow output mappings
    let output = if workflow_error.is_none() {
        let mut output_map = serde_json::Map::new();
        for (key, template) in &workflow.outputs {
            let value = ctx.interpolate(template);
            // Try to parse as JSON, fallback to string
            let json_value = serde_json::from_str(&value).unwrap_or(Value::String(value));
            output_map.insert(key.clone(), json_value);
        }
        Some(Value::Object(output_map))
    } else {
        None
    };

    let result = ExecuteWorkflowResult {
        success: workflow_error.is_none(),
        output,
        steps: Some(step_results),
        error: workflow_error,
    };

    let result_value = serde_json::to_value(result).unwrap_or_else(|_| {
        serde_json::json!({
            "success": false,
            "output": null,
            "steps": null,
            "error": "Failed to serialize workflow result"
        })
    });

    JsonRpcResponse::success(request.id.clone(), result_value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use colloid_core::WorkflowStep;
    use std::collections::HashMap;

    #[test]
    fn test_workflow_registry() {
        let registry = WorkflowRegistry::new();

        let workflow = Workflow {
            name: "test-workflow".to_string(),
            description: Some("A test workflow".to_string()),
            steps: vec![WorkflowStep {
                id: "step1".to_string(),
                tool: "server:tool".to_string(),
                inputs: HashMap::new(),
                depends_on: vec![],
                condition: None,
            }],
            outputs: HashMap::new(),
        };

        registry.register(workflow.clone());

        assert_eq!(registry.list().len(), 1);
        assert!(registry.get("test-workflow").is_some());
        assert!(registry.get("nonexistent").is_none());

        let removed = registry.remove("test-workflow");
        assert!(removed.is_some());
        assert_eq!(registry.list().len(), 0);
    }

    #[test]
    fn test_handle_workflows_list_empty() {
        let registry = WorkflowRegistry::new();
        let request = JsonRpcRequest::new(1i64, "workflows/list");

        let response = handle_workflows_list(&registry, &request);
        assert!(response.error.is_none());

        let result: ListWorkflowsResult = serde_json::from_value(response.result.unwrap()).unwrap();
        assert!(result.workflows.is_empty());
    }

    #[test]
    fn test_handle_workflows_list_with_workflows() {
        let registry = WorkflowRegistry::new();

        registry.register(Workflow {
            name: "workflow1".to_string(),
            description: Some("First workflow".to_string()),
            steps: vec![WorkflowStep {
                id: "s1".to_string(),
                tool: "t:a".to_string(),
                inputs: HashMap::new(),
                depends_on: vec![],
                condition: None,
            }],
            outputs: HashMap::new(),
        });

        registry.register(Workflow {
            name: "workflow2".to_string(),
            description: None,
            steps: vec![
                WorkflowStep {
                    id: "s1".to_string(),
                    tool: "t:b".to_string(),
                    inputs: HashMap::new(),
                    depends_on: vec![],
                    condition: None,
                },
                WorkflowStep {
                    id: "s2".to_string(),
                    tool: "t:c".to_string(),
                    inputs: HashMap::new(),
                    depends_on: vec!["s1".to_string()],
                    condition: None,
                },
            ],
            outputs: HashMap::new(),
        });

        let request = JsonRpcRequest::new(1i64, "workflows/list");
        let response = handle_workflows_list(&registry, &request);
        assert!(response.error.is_none());

        let result: ListWorkflowsResult = serde_json::from_value(response.result.unwrap()).unwrap();
        assert_eq!(result.workflows.len(), 2);
    }
}
