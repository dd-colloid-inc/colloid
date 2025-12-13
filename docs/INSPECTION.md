# MCP Call Inspection

Real-time policy enforcement, audit logging, and data protection for all MCP calls.

## Overview

MCP Call Inspection provides a comprehensive framework for:

- **Policy Enforcement**: Block, allow, or modify requests based on configurable rules
- **Data Protection**: Redact sensitive data from requests and responses
- **Rate Limiting**: Control request rates per user, session, tool, or globally
- **Alerting**: Send notifications for security-relevant events
- **Audit Logging**: Track all inspection events for compliance
- **Metrics**: Monitor inspection activity with Prometheus-compatible metrics

## Architecture

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         MCP Request Flow                                 │
│                                                                          │
│  Request ──> InspectionEngine ──> Policy Evaluation ──> Actions          │
│                    │                     │                  │            │
│                    │                     │                  ├─> Block    │
│                    │                     │                  ├─> Redact   │
│                    │                     │                  ├─> RateLimit│
│                    │                     │                  ├─> Alert    │
│                    │                     │                  ├─> Log      │
│                    │                     │                  └─> Transform│
│                    │                     │                               │
│                    │                     └──> Metrics                    │
│                    │                                                     │
│                    └──> Audit Logger ──> Event Handlers                  │
└─────────────────────────────────────────────────────────────────────────┘
```

## Configuration

### Basic Configuration

```yaml
# config.yaml
inspection:
  enabled: true
  log_level: info
  log_all_requests: false

  policies:
    - name: my-policy
      priority: 100
      match:
        tools:
          - "github:*"
      actions:
        - type: log
          level: info
```

### Full Configuration Reference

```yaml
inspection:
  # Enable/disable inspection
  enabled: true

  # Log level: trace, debug, info, warn, error
  log_level: info

  # Log all requests (even those that pass)
  log_all_requests: false

  # Policy definitions
  policies:
    - name: policy-name           # Required: unique identifier
      description: "Description"  # Optional: human-readable description
      enabled: true               # Optional: enable/disable (default: true)
      priority: 100               # Optional: higher = evaluated first (default: 0)
      bypass_roles:               # Optional: roles that skip this policy
        - admin

      # Match conditions (all must match)
      match:
        # Tool patterns (any must match)
        tools:
          - "github:*"           # Glob pattern
          - "slack:send_*"       # Glob pattern
          - "regex:^db:.*"       # Regex pattern

        # Method patterns (any must match)
        methods:
          - "tools/call"
          - "resources/read"

        # Role conditions
        roles:                    # User must have any of these roles
          - developer
          - admin
        not_roles:                # User must NOT have any of these roles
          - restricted

        # Subject patterns (any must match)
        subjects:
          - "*@company.com"      # Glob pattern
          - "service-account"    # Exact match

        # Argument conditions
        arguments:
          path_exists: "$.password"         # JSON path exists
          path_equals:                       # JSON path equals value
            path: "$.action"
            value: "delete"
          path_contains:                     # JSON path contains string
            path: "$.query"
            substring: "DROP TABLE"
          size_exceeds: 1048576              # Payload size in bytes

        # Match all requests
        all: true

      # Actions to execute (in order)
      actions:
        - type: block
          message: "Request blocked"
          error_code: -32103

        - type: redact
          fields:
            - password
            - secret
            - api_key
          patterns:
            - '\b\d{4}[-\s]?\d{4}[-\s]?\d{4}[-\s]?\d{4}\b'

        - type: rate_limit
          max_requests: 100
          window: 60s
          key_type: user  # user, session, tool, global

        - type: alert
          severity: high  # low, medium, high, critical
          message: "Alert: {{subject}} called {{tool}}"
          webhook_url: "https://alerts.example.com/hook"

        - type: log
          level: info
          message: "Request logged"
          log_request: true
          log_response: true

        - type: transform
          remove_fields:
            - internal_id
          set_fields:
            modified: true
```

## Pattern Matching

### Tool Patterns

| Pattern | Description | Example Match |
|---------|-------------|---------------|
| `github:create_issue` | Exact match | `github:create_issue` |
| `github:*` | Glob - all tools from server | `github:create_issue`, `github:list_repos` |
| `*:delete*` | Glob - any server, tool contains "delete" | `db:delete_row`, `github:delete_branch` |
| `regex:^(github\|gitlab):.*` | Regex pattern | `github:anything`, `gitlab:anything` |

### Role Patterns

```yaml
# User must have "admin" role
roles:
  - admin

# User must have any of these roles
roles:
  - admin
  - superuser

# User must NOT have "restricted" role
not_roles:
  - restricted
```

### Subject Patterns

```yaml
# Any email from company.com domain
subjects:
  - "*@company.com"

# Specific service accounts
subjects:
  - "service-api"
  - "automation-bot"
```

## Actions

### Block Action

Deny the request with an error response.

```yaml
actions:
  - type: block
    message: "This tool is not allowed"
    error_code: -32103  # Optional: JSON-RPC error code
```

### Redact Action

Mask sensitive data in requests and responses.

```yaml
actions:
  - type: redact
    fields:                    # Field names to redact
      - password
      - secret
      - api_key
      - token
      - authorization
    patterns:                  # Regex patterns to match and redact
      - '\b\d{4}[-\s]?\d{4}[-\s]?\d{4}[-\s]?\d{4}\b'  # Credit cards
      - '\b\d{3}-\d{2}-\d{4}\b'                        # SSN
      - 'Bearer [A-Za-z0-9\-_]+'                       # Bearer tokens
    replacement: "[REDACTED]"  # Optional: replacement text
    redact_request: true       # Optional: redact in request
    redact_response: true      # Optional: redact in response
```

### Rate Limit Action

Control request rates using token bucket algorithm.

```yaml
actions:
  - type: rate_limit
    max_requests: 100          # Requests allowed per window
    window: 60s                # Time window (supports: s, m, h)
    key_type: user             # Rate limit key type
```

Key types:
- `user` - Per user/subject
- `session` - Per session ID
- `tool` - Per tool name
- `global` - Global across all requests

### Alert Action

Send notifications for security events.

```yaml
actions:
  - type: alert
    severity: high             # low, medium, high, critical
    message: "Alert: {{subject}} attempted {{tool}}"
    channels:                  # Alert channels
      - log
      - webhook
    webhook_url: "https://alerts.example.com/hook"
```

Template variables:
- `{{subject}}` - User subject/email
- `{{session_id}}` - Session ID
- `{{tool}}` - Tool name
- `{{server}}` - Server ID
- `{{client_ip}}` - Client IP address

### Log Action

Record detailed logs for requests.

```yaml
actions:
  - type: log
    level: info               # trace, debug, info, warn, error
    message: "Request processed"
    log_request: true         # Include request details
    log_response: true        # Include response details
```

### Transform Action

Modify requests or responses.

```yaml
actions:
  - type: transform
    remove_fields:            # Fields to remove
      - internal_id
      - debug_info
    set_fields:               # Fields to add/modify
      gateway_processed: true
      timestamp: "{{now}}"
    transform_request: true   # Apply to request
    transform_response: true  # Apply to response
```

## Policy Examples

### Block Dangerous System Tools

```yaml
policies:
  - name: block-system-tools
    description: "Block dangerous system-level tools"
    priority: 100
    bypass_roles:
      - admin
    match:
      tools:
        - "system:*"
        - "shell:*"
        - "*:execute"
        - "*:exec"
        - "*:run_command"
    actions:
      - type: block
        message: "System tools are not allowed"
        error_code: -32103
      - type: alert
        severity: high
        message: "Blocked system tool attempt by {{subject}}"
```

### Rate Limit by User

```yaml
policies:
  - name: user-rate-limit
    description: "Rate limit tool calls per user"
    priority: 90
    match:
      methods:
        - "tools/call"
    actions:
      - type: rate_limit
        max_requests: 100
        window: 60s
        key_type: user
```

### Redact Sensitive Data

```yaml
policies:
  - name: redact-pii
    description: "Redact personally identifiable information"
    priority: 80
    match:
      all: true
    actions:
      - type: redact
        fields:
          - password
          - secret
          - api_key
          - token
          - ssn
          - credit_card
        patterns:
          - '\b\d{3}-\d{2}-\d{4}\b'                        # SSN
          - '\b\d{4}[-\s]?\d{4}[-\s]?\d{4}[-\s]?\d{4}\b'  # Credit card
          - '\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Z|a-z]{2,}\b'  # Email
```

### Alert on Sensitive Operations

```yaml
policies:
  - name: alert-sensitive-ops
    description: "Alert on delete/remove operations"
    priority: 70
    match:
      tools:
        - "*:delete*"
        - "*:remove*"
        - "*:drop*"
      not_roles:
        - admin
    actions:
      - type: alert
        severity: high
        message: "Sensitive operation by {{subject}} on {{tool}}"
        webhook_url: "https://security-alerts.example.com/webhook"
      - type: log
        level: warn
        message: "Sensitive operation detected"
        log_request: true
```

### Audit Admin Actions

```yaml
policies:
  - name: audit-admin
    description: "Log all admin actions"
    priority: 50
    match:
      roles:
        - admin
    actions:
      - type: log
        level: info
        message: "Admin action"
        log_request: true
        log_response: true
```

### Block by IP Range

```yaml
policies:
  - name: block-external-ips
    description: "Block non-internal IPs from sensitive tools"
    priority: 100
    match:
      tools:
        - "database:*"
        - "internal:*"
      # Note: client_ip matching requires custom matcher
    actions:
      - type: block
        message: "Access denied from external network"
```

## Metrics

The inspection engine exposes Prometheus-compatible metrics:

### Available Metrics

| Metric | Type | Description |
|--------|------|-------------|
| `colloid_inspection_requests_total` | Counter | Total requests inspected |
| `colloid_inspection_requests_passed` | Counter | Requests that passed |
| `colloid_inspection_requests_blocked` | Counter | Requests blocked |
| `colloid_inspection_requests_rate_limited` | Counter | Requests rate limited |
| `colloid_inspection_alerts_total` | Counter | Alerts triggered |
| `colloid_inspection_block_rate` | Gauge | Current block rate |
| `colloid_inspection_latency_seconds` | Histogram | Inspection latency |
| `colloid_inspection_policy_matches_total` | Counter | Policy match counts (by policy) |
| `colloid_inspection_tool_calls_total` | Counter | Tool call counts (by tool) |

### Prometheus Endpoint

```
GET /metrics
```

Example output:

```prometheus
# HELP colloid_inspection_requests_total Total requests inspected
# TYPE colloid_inspection_requests_total counter
colloid_inspection_requests_total 12345

# HELP colloid_inspection_requests_blocked Requests blocked by policy
# TYPE colloid_inspection_requests_blocked counter
colloid_inspection_requests_blocked 42

# HELP colloid_inspection_block_rate Current block rate
# TYPE colloid_inspection_block_rate gauge
colloid_inspection_block_rate 0.0034

# HELP colloid_inspection_policy_matches_total Policy match counts
# TYPE colloid_inspection_policy_matches_total counter
colloid_inspection_policy_matches_total{policy="block-system-tools"} 42
colloid_inspection_policy_matches_total{policy="redact-pii"} 1000
```

## Audit Logging

### Event Types

| Event Type | Description |
|------------|-------------|
| `request_received` | Request received for inspection |
| `request_passed` | Request passed all policies |
| `request_blocked` | Request blocked by policy |
| `request_rate_limited` | Request rate limited |
| `data_redacted` | Data was redacted |
| `alert_triggered` | Alert was triggered |
| `policy_matched` | Policy matched a request |
| `error` | Inspection error occurred |

### Event Structure

```json
{
  "id": "evt-abc123",
  "event_type": "request_blocked",
  "timestamp": "2024-01-15T10:30:00Z",
  "request_id": "req-xyz789",
  "session_id": "sess-456",
  "subject": "user@example.com",
  "roles": ["developer"],
  "method": "tools/call",
  "tool_name": "system:execute",
  "server_id": "system",
  "client_ip": "192.168.1.100",
  "policy_name": "block-system-tools",
  "action": "block",
  "duration_us": 150,
  "data": {
    "reason": "System tools are not allowed"
  }
}
```

### Custom Event Handlers

You can implement custom event handlers for external integrations:

```rust
use colloid_core::inspection::{InspectionEventHandler, InspectionEvent};
use async_trait::async_trait;

pub struct SplunkHandler {
    endpoint: String,
}

#[async_trait]
impl InspectionEventHandler for SplunkHandler {
    async fn handle(&self, event: &InspectionEvent) {
        // Send to Splunk
    }

    fn name(&self) -> &'static str {
        "splunk"
    }
}
```

## Best Practices

### Policy Ordering

1. **Block policies first** (priority 100+) - Stop dangerous requests early
2. **Rate limiting** (priority 80-99) - Protect against abuse
3. **Redaction policies** (priority 60-79) - Clean data before logging
4. **Alert policies** (priority 40-59) - Notify on important events
5. **Audit logging** (priority 20-39) - Log everything else

### Performance Considerations

- Keep policy count reasonable (<50 policies)
- Use exact matches when possible (faster than glob/regex)
- Set appropriate rate limit windows (too short = more memory)
- Disable `log_all_requests` in production unless needed

### Security Recommendations

1. Always include admin bypass for block policies
2. Use high-priority block policies for security rules
3. Enable alerts for security-sensitive operations
4. Redact PII in all environments
5. Review audit logs regularly

## Troubleshooting

### Request Blocked Unexpectedly

Check which policy blocked the request:

```bash
# Enable debug logging
RUST_LOG=colloid_core::inspection=debug cargo run
```

Look for log entries with `policy_matched` and `request_blocked` events.

### Rate Limiting Not Working

Verify:
1. Policy priority is appropriate
2. `key_type` matches your use case
3. Window duration is correct (supports `s`, `m`, `h`)

### Redaction Not Applied

Check:
1. Field names match exactly (case-sensitive)
2. Regex patterns are valid
3. `redact_request`/`redact_response` flags are set

### High Latency

If inspection adds latency:
1. Reduce number of policies
2. Simplify regex patterns
3. Check rate limiter memory usage
4. Review metrics for bottlenecks
