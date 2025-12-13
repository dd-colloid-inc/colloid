# Workflows Guide

Chain multiple MCP tool calls into automated workflows.

## Overview

Workflows allow you to orchestrate multiple tool calls with:
- Sequential and parallel execution
- Conditional branching
- Variable interpolation between steps
- Error handling and retries
- Timeout per step

```
┌─────────────────────────────────────────────────────────────────────┐
│                    Workflow: Create PR with Review                   │
│                                                                      │
│  ┌─────────────┐     ┌─────────────┐     ┌─────────────┐           │
│  │   Step 1    │────>│   Step 2    │────>│   Step 3    │           │
│  │ github:     │     │ github:     │     │ slack:      │           │
│  │ create_pr   │     │ request_    │     │ send_       │           │
│  │             │     │ review      │     │ message     │           │
│  └─────────────┘     └─────────────┘     └─────────────┘           │
│        │                   │                   │                    │
│        ▼                   ▼                   ▼                    │
│  {pr_url: ...}      {reviewers: ...}    {notified: true}           │
│                                                                      │
│  Output: Combined result from all steps                             │
└─────────────────────────────────────────────────────────────────────┘
```

---

## Workflow Definition

### YAML Configuration

```yaml
# config/workflows/create-pr-review.yaml
name: create-pr-with-review
description: Create a PR and request reviews

inputs:
  repo:
    type: string
    required: true
  branch:
    type: string
    required: true
  title:
    type: string
    required: true
  reviewers:
    type: array
    items: string
    default: []

steps:
  - id: create_pr
    tool: github:create_pull_request
    inputs:
      owner: "{{ inputs.repo | split('/') | first }}"
      repo: "{{ inputs.repo | split('/') | last }}"
      head: "{{ inputs.branch }}"
      base: main
      title: "{{ inputs.title }}"
    timeout: 30s

  - id: request_review
    tool: github:request_review
    depends_on: [create_pr]
    condition: "{{ steps.create_pr.result.number is defined }}"
    inputs:
      owner: "{{ inputs.repo | split('/') | first }}"
      repo: "{{ inputs.repo | split('/') | last }}"
      pull_number: "{{ steps.create_pr.result.number }}"
      reviewers: "{{ inputs.reviewers }}"
    on_error: continue

  - id: notify_slack
    tool: slack:send_message
    depends_on: [create_pr]
    inputs:
      channel: "#dev-prs"
      text: "New PR: {{ steps.create_pr.result.html_url }}"

outputs:
  pr_url: "{{ steps.create_pr.result.html_url }}"
  pr_number: "{{ steps.create_pr.result.number }}"
  reviewers_assigned: "{{ steps.request_review.success }}"
```

---

## Step Configuration

### Basic Step

```yaml
steps:
  - id: step_id           # Unique identifier
    tool: server:tool     # Namespaced tool name
    inputs:               # Tool arguments
      arg1: value1
      arg2: "{{ inputs.param }}"
```

### Step with Dependencies

```yaml
steps:
  - id: step1
    tool: github:get_repo
    inputs:
      owner: myorg
      repo: myrepo

  - id: step2
    tool: github:list_issues
    depends_on: [step1]   # Wait for step1 to complete
    inputs:
      owner: "{{ steps.step1.result.owner.login }}"
      repo: "{{ steps.step1.result.name }}"
```

### Conditional Execution

```yaml
steps:
  - id: check_status
    tool: github:get_pr_status
    inputs:
      pr_number: 123

  - id: merge_pr
    tool: github:merge_pull_request
    depends_on: [check_status]
    condition: "{{ steps.check_status.result.mergeable == true }}"
    inputs:
      pr_number: 123
```

### Error Handling

```yaml
steps:
  - id: risky_step
    tool: external:api_call
    timeout: 60s
    on_error: continue    # continue | retry | abort (default)
    retry:
      max_attempts: 3
      delay: 5s
      backoff: exponential

  - id: fallback_step
    tool: internal:fallback
    condition: "{{ steps.risky_step.error is defined }}"
```

### Parallel Execution

Steps without dependencies run in parallel:

```yaml
steps:
  # These run in parallel
  - id: fetch_github
    tool: github:get_repo
    inputs: { repo: myrepo }

  - id: fetch_slack
    tool: slack:get_channel
    inputs: { channel: dev }

  # This waits for both
  - id: combine
    tool: internal:merge
    depends_on: [fetch_github, fetch_slack]
    inputs:
      github: "{{ steps.fetch_github.result }}"
      slack: "{{ steps.fetch_slack.result }}"
```

---

## Template Syntax

Workflows use Jinja2-style templating:

### Variable Access

```yaml
# Input variables
"{{ inputs.repo }}"

# Step results
"{{ steps.step_id.result }}"
"{{ steps.step_id.result.nested.field }}"

# Step metadata
"{{ steps.step_id.success }}"      # boolean
"{{ steps.step_id.error }}"        # error message if failed
"{{ steps.step_id.duration_ms }}"  # execution time
```

### Filters

```yaml
# String manipulation
"{{ inputs.name | upper }}"
"{{ inputs.name | lower }}"
"{{ inputs.name | trim }}"
"{{ inputs.repo | split('/') | first }}"
"{{ inputs.repo | split('/') | last }}"

# JSON
"{{ steps.result | tojson }}"
"{{ inputs.data | fromjson }}"

# Default values
"{{ inputs.optional | default('fallback') }}"

# Conditionals
"{{ 'yes' if inputs.flag else 'no' }}"
```

### Expressions

```yaml
# Comparisons
condition: "{{ inputs.count > 10 }}"
condition: "{{ inputs.status == 'ready' }}"
condition: "{{ inputs.name is defined }}"

# Logical operators
condition: "{{ inputs.a and inputs.b }}"
condition: "{{ inputs.a or inputs.b }}"
condition: "{{ not inputs.disabled }}"

# List operations
condition: "{{ 'admin' in inputs.roles }}"
condition: "{{ inputs.items | length > 0 }}"
```

---

## API Usage

### List Workflows

```bash
curl -X POST http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key" \
  -d '{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "workflows/list"
  }'
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "workflows": [
      {
        "name": "create-pr-with-review",
        "description": "Create a PR and request reviews",
        "inputs": {
          "repo": { "type": "string", "required": true },
          "branch": { "type": "string", "required": true },
          "reviewers": { "type": "array", "default": [] }
        }
      }
    ]
  }
}
```

### Execute Workflow

```bash
curl -X POST http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key" \
  -d '{
    "jsonrpc": "2.0",
    "id": 2,
    "method": "workflows/execute",
    "params": {
      "name": "create-pr-with-review",
      "inputs": {
        "repo": "myorg/myrepo",
        "branch": "feature-branch",
        "title": "Add new feature",
        "reviewers": ["user1", "user2"]
      }
    }
  }'
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "result": {
    "workflow": "create-pr-with-review",
    "status": "completed",
    "duration_ms": 2345,
    "steps": {
      "create_pr": {
        "status": "success",
        "duration_ms": 1200,
        "result": { "number": 42, "html_url": "..." }
      },
      "request_review": {
        "status": "success",
        "duration_ms": 500
      },
      "notify_slack": {
        "status": "success",
        "duration_ms": 300
      }
    },
    "outputs": {
      "pr_url": "https://github.com/myorg/myrepo/pull/42",
      "pr_number": 42,
      "reviewers_assigned": true
    }
  }
}
```

---

## Built-in Workflows

### CI/CD Integration

```yaml
name: deploy-preview
description: Deploy preview environment for PR

inputs:
  pr_number: { type: integer, required: true }

steps:
  - id: get_pr
    tool: github:get_pull_request
    inputs:
      pr_number: "{{ inputs.pr_number }}"

  - id: deploy
    tool: vercel:deploy
    inputs:
      branch: "{{ steps.get_pr.result.head.ref }}"
      
  - id: comment
    tool: github:create_comment
    depends_on: [deploy]
    inputs:
      pr_number: "{{ inputs.pr_number }}"
      body: "Preview deployed: {{ steps.deploy.result.url }}"
```

### Issue Triage

```yaml
name: triage-issue
description: Auto-triage new issues

inputs:
  issue_number: { type: integer, required: true }

steps:
  - id: get_issue
    tool: github:get_issue
    inputs:
      issue_number: "{{ inputs.issue_number }}"

  - id: analyze
    tool: ai:classify_text
    inputs:
      text: "{{ steps.get_issue.result.body }}"
      categories: [bug, feature, question, docs]

  - id: add_label
    tool: github:add_labels
    depends_on: [analyze]
    inputs:
      issue_number: "{{ inputs.issue_number }}"
      labels: ["{{ steps.analyze.result.category }}"]

  - id: assign
    tool: github:assign_issue
    depends_on: [analyze]
    condition: "{{ steps.analyze.result.category == 'bug' }}"
    inputs:
      issue_number: "{{ inputs.issue_number }}"
      assignees: ["oncall-engineer"]
```

---

## Configuration

### Loading Workflows

```yaml
# config.yaml
workflows:
  # Load from directory
  directory: "./workflows"
  
  # Or inline definitions
  definitions:
    - name: simple-workflow
      steps:
        - id: step1
          tool: github:list_repos
```

### Workflow Settings

```yaml
workflows:
  # Global settings
  default_timeout: 300s
  max_parallel_steps: 10
  max_workflow_depth: 5  # Nested workflow calls
  
  # Execution limits
  limits:
    max_steps: 50
    max_duration: 600s
    max_retries: 3
```

---

## Error Handling

### Error Types

| Error | Description |
|-------|-------------|
| `StepTimeout` | Step exceeded timeout |
| `StepFailed` | Tool returned error |
| `ConditionFailed` | Condition evaluation error |
| `DependencyFailed` | Required step failed |
| `ValidationError` | Invalid inputs |

### Error Response

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "result": {
    "workflow": "my-workflow",
    "status": "failed",
    "error": {
      "step": "risky_step",
      "type": "StepTimeout",
      "message": "Step exceeded 30s timeout"
    },
    "steps": {
      "step1": { "status": "success" },
      "risky_step": { "status": "failed", "error": "timeout" },
      "step3": { "status": "skipped", "reason": "dependency_failed" }
    }
  }
}
```

---

## Implementation

```rust
// colloid-core/src/workflow/mod.rs

pub struct WorkflowEngine {
    templates: Environment<'static>,
}

impl WorkflowEngine {
    pub async fn execute(
        &self,
        workflow: &Workflow,
        inputs: Value,
        gateway: &Gateway,
        identity: &Identity,
    ) -> Result<WorkflowResult> {
        let mut ctx = WorkflowContext::new(inputs);
        
        // Topological sort for execution order
        let execution_order = self.topological_sort(&workflow.steps)?;
        
        for batch in execution_order {
            // Execute independent steps in parallel
            let futures: Vec<_> = batch
                .iter()
                .filter(|step| self.should_execute(step, &ctx))
                .map(|step| self.execute_step(step, &ctx, gateway, identity))
                .collect();
            
            let results = futures::future::join_all(futures).await;
            
            for (step_id, result) in results {
                ctx.record_step(step_id, result?);
            }
        }
        
        Ok(self.build_result(workflow, &ctx))
    }
}
```

---

## See Also

- [API Reference](API.md) - Workflow API endpoints
- [Configuration](CONFIGURATION.md) - Workflow configuration
- [CLAUDE.md](../CLAUDE.md#workflow-engine) - Implementation details
