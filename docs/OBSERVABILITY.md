# Observability Guide

Monitoring, tracing, and logging for Colloid MCP Gateway.

## Overview

Colloid provides comprehensive observability through:
- **Metrics** - Prometheus-compatible metrics
- **Tracing** - Distributed tracing with OpenTelemetry
- **Logging** - Structured JSON logging
- **Health Checks** - Liveness and readiness probes

```
┌─────────────────────────────────────────────────────────────────────┐
│                      Observability Stack                             │
│                                                                      │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐                 │
│  │   Metrics   │  │   Traces    │  │    Logs     │                 │
│  │ Prometheus  │  │   Jaeger    │  │    Loki     │                 │
│  └──────┬──────┘  └──────┬──────┘  └──────┬──────┘                 │
│         │                │                │                         │
│         └────────────────┼────────────────┘                         │
│                          │                                          │
│                   ┌──────▼──────┐                                   │
│                   │   Grafana   │                                   │
│                   │  Dashboard  │                                   │
│                   └─────────────┘                                   │
└─────────────────────────────────────────────────────────────────────┘
```

---

## OpenTelemetry Integration

### Configuration

```yaml
telemetry:
  service_name: "colloid"
  environment: "production"
  
  # OTLP Exporter
  otlp:
    endpoint: "http://otel-collector:4317"
    protocol: grpc  # or http
    headers:
      Authorization: "Bearer ${OTEL_TOKEN}"
  
  # Traces
  traces:
    enabled: true
    sampling_ratio: 0.1      # 10% in production
    # sampling_ratio: 1.0    # 100% in development
  
  # Metrics
  metrics:
    enabled: true
    export_interval: 15s
  
  # Logs (OTLP export)
  logs:
    enabled: true
    level: info
```

### Trace Propagation

Colloid propagates trace context through:
- W3C Trace Context headers
- B3 headers (Zipkin compatibility)

```
Client Request
    │
    │  traceparent: 00-abc123-def456-01
    │  tracestate: colloid=...
    ▼
┌─────────────────────────────────────────────────────────────────────┐
│                        Colloid Gateway                               │
│                                                                      │
│  Span: mcp.request                                                  │
│  ├── Span: auth.validate                                            │
│  ├── Span: rbac.check                                               │
│  └── Span: tool.call                                                │
│       └── Span: server.github.create_issue                          │
└─────────────────────────────────────────────────────────────────────┘
    │
    │  traceparent: 00-abc123-ghi789-01
    ▼
MCP Server
```

---

## Metrics

### Available Metrics

| Metric | Type | Description |
|--------|------|-------------|
| `colloid_requests_total` | Counter | Total requests by method, status |
| `colloid_request_duration_seconds` | Histogram | Request latency |
| `colloid_tool_calls_total` | Counter | Tool executions by server, tool |
| `colloid_tool_duration_seconds` | Histogram | Tool execution time |
| `colloid_active_sessions` | Gauge | Current active sessions |
| `colloid_server_connections` | Gauge | Connections per MCP server |
| `colloid_circuit_breaker_state` | Gauge | Circuit breaker state (0=closed, 1=open) |
| `colloid_rate_limit_rejections_total` | Counter | Rate limit rejections |
| `colloid_auth_attempts_total` | Counter | Auth attempts by method, result |

### Prometheus Endpoint

```bash
curl http://localhost:3001/metrics
```

**Response:**
```prometheus
# HELP colloid_requests_total Total MCP requests
# TYPE colloid_requests_total counter
colloid_requests_total{method="tools/list",status="success"} 1234
colloid_requests_total{method="tools/call",status="success"} 5678
colloid_requests_total{method="tools/call",status="error"} 12

# HELP colloid_request_duration_seconds Request duration
# TYPE colloid_request_duration_seconds histogram
colloid_request_duration_seconds_bucket{method="tools/call",le="0.01"} 100
colloid_request_duration_seconds_bucket{method="tools/call",le="0.1"} 500
colloid_request_duration_seconds_bucket{method="tools/call",le="1"} 800
colloid_request_duration_seconds_bucket{method="tools/call",le="+Inf"} 812

# HELP colloid_active_sessions Current active sessions
# TYPE colloid_active_sessions gauge
colloid_active_sessions 42

# HELP colloid_tool_calls_total Tool executions
# TYPE colloid_tool_calls_total counter
colloid_tool_calls_total{server="github",tool="create_issue",status="success"} 234
colloid_tool_calls_total{server="github",tool="list_commits",status="success"} 567
```

### Custom Metrics

```rust
use opentelemetry::{global, KeyValue};

// Counter
let counter = global::meter("colloid")
    .u64_counter("custom_events")
    .with_description("Custom event counter")
    .init();

counter.add(1, &[KeyValue::new("type", "my_event")]);

// Histogram
let histogram = global::meter("colloid")
    .f64_histogram("custom_duration")
    .with_unit("s")
    .init();

histogram.record(0.5, &[KeyValue::new("operation", "my_op")]);
```

---

## Tracing

### Span Attributes

```rust
#[tracing::instrument(
    name = "mcp.request",
    skip(state, request),
    fields(
        otel.kind = "server",
        mcp.method = %request.method,
        mcp.session_id = %session_id,
        user.subject = %identity.subject,
    )
)]
pub async fn handle_request(...) {
    // Span automatically created
}
```

### Standard Attributes

| Attribute | Description |
|-----------|-------------|
| `mcp.method` | MCP method name |
| `mcp.session_id` | Session identifier |
| `mcp.tool.name` | Tool being called |
| `mcp.tool.server_id` | Target server |
| `user.subject` | Authenticated user |
| `http.method` | HTTP method |
| `http.status_code` | Response status |
| `error.message` | Error description |

### Trace Example

```
Trace: abc123def456
│
├── Span: http.request (2.5s)
│   ├── http.method: POST
│   ├── http.url: /mcp
│   └── http.status_code: 200
│
├── Span: auth.validate (5ms)
│   ├── auth.method: api_key
│   └── auth.subject: user@example.com
│
├── Span: mcp.request (2.4s)
│   ├── mcp.method: tools/call
│   └── mcp.session_id: sess_123
│
└── Span: tool.call (2.3s)
    ├── mcp.tool.name: github:create_issue
    ├── mcp.tool.server_id: github
    └── Span: server.send (2.2s)
        └── server.id: github
```

---

## Logging

### Configuration

```yaml
logging:
  level: info              # trace, debug, info, warn, error
  format: json             # json or pretty
  
  # Output destinations
  outputs:
    - type: stdout
    - type: file
      path: /var/log/colloid/colloid.log
      rotation:
        max_size: 100MB
        max_files: 10
  
  # Field filtering
  redact_fields:
    - password
    - token
    - api_key
    - secret
```

### Log Format

```json
{
  "timestamp": "2025-12-13T12:00:00.000Z",
  "level": "INFO",
  "target": "colloid::handlers::mcp",
  "message": "Processing MCP request",
  "span": {
    "mcp.method": "tools/call",
    "mcp.session_id": "sess_123",
    "user.subject": "user@example.com"
  },
  "trace_id": "abc123def456",
  "span_id": "789xyz"
}
```

### Log Levels

| Level | Use Case |
|-------|----------|
| `error` | Failures requiring attention |
| `warn` | Degraded behavior, recoverable errors |
| `info` | Normal operations, requests |
| `debug` | Detailed debugging info |
| `trace` | Very verbose, per-message logging |

### Environment Variable

```bash
# Set log level
RUST_LOG=colloid=debug cargo run

# Multiple targets
RUST_LOG=colloid=debug,colloid_server=trace cargo run

# Filter specific modules
RUST_LOG=colloid::handlers=debug,colloid::middleware=info cargo run
```

---

## Health Checks

### Endpoints

| Endpoint | Purpose | Response |
|----------|---------|----------|
| `/health` | Overall health | `{"status": "healthy"}` |
| `/health/live` | Liveness probe | 200 or 503 |
| `/health/ready` | Readiness probe | 200 or 503 |

### Health Response

```json
{
  "status": "healthy",
  "version": "0.1.0",
  "uptime_seconds": 3600,
  "checks": {
    "servers": {
      "status": "healthy",
      "details": {
        "github": "running",
        "slack": "running"
      }
    },
    "memory": {
      "status": "healthy",
      "used_mb": 128,
      "limit_mb": 512
    }
  }
}
```

### Kubernetes Probes

```yaml
livenessProbe:
  httpGet:
    path: /health/live
    port: 3001
  initialDelaySeconds: 10
  periodSeconds: 30
  failureThreshold: 3

readinessProbe:
  httpGet:
    path: /health/ready
    port: 3001
  initialDelaySeconds: 5
  periodSeconds: 10
  failureThreshold: 3
```

---

## Alerting

### Prometheus Alert Rules

```yaml
# prometheus-rules.yaml
groups:
  - name: colloid
    rules:
      # High error rate
      - alert: ColloidHighErrorRate
        expr: |
          sum(rate(colloid_requests_total{status="error"}[5m]))
          / sum(rate(colloid_requests_total[5m])) > 0.05
        for: 5m
        labels:
          severity: critical
        annotations:
          summary: "High error rate ({{ $value | humanizePercentage }})"

      # High latency
      - alert: ColloidHighLatency
        expr: |
          histogram_quantile(0.95, rate(colloid_request_duration_seconds_bucket[5m])) > 2
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "P95 latency above 2s"

      # Circuit breaker open
      - alert: ColloidCircuitBreakerOpen
        expr: colloid_circuit_breaker_state == 1
        for: 1m
        labels:
          severity: warning
        annotations:
          summary: "Circuit breaker open for {{ $labels.server }}"

      # Server down
      - alert: ColloidServerDown
        expr: colloid_server_connections == 0
        for: 2m
        labels:
          severity: critical
        annotations:
          summary: "MCP server {{ $labels.server }} is down"
```

---

## Grafana Dashboards

### Request Overview

```json
{
  "panels": [
    {
      "title": "Request Rate",
      "type": "graph",
      "targets": [{
        "expr": "sum(rate(colloid_requests_total[5m]))",
        "legendFormat": "req/s"
      }]
    },
    {
      "title": "Error Rate",
      "type": "gauge",
      "targets": [{
        "expr": "sum(rate(colloid_requests_total{status=\"error\"}[5m])) / sum(rate(colloid_requests_total[5m])) * 100"
      }],
      "thresholds": [
        { "value": 1, "color": "yellow" },
        { "value": 5, "color": "red" }
      ]
    },
    {
      "title": "Latency Percentiles",
      "type": "graph",
      "targets": [
        { "expr": "histogram_quantile(0.50, rate(colloid_request_duration_seconds_bucket[5m]))", "legendFormat": "p50" },
        { "expr": "histogram_quantile(0.95, rate(colloid_request_duration_seconds_bucket[5m]))", "legendFormat": "p95" },
        { "expr": "histogram_quantile(0.99, rate(colloid_request_duration_seconds_bucket[5m]))", "legendFormat": "p99" }
      ]
    }
  ]
}
```

### Tool Analytics

```json
{
  "panels": [
    {
      "title": "Tool Calls by Server",
      "type": "piechart",
      "targets": [{
        "expr": "sum by (server) (rate(colloid_tool_calls_total[1h]))"
      }]
    },
    {
      "title": "Slowest Tools",
      "type": "table",
      "targets": [{
        "expr": "topk(10, histogram_quantile(0.95, rate(colloid_tool_duration_seconds_bucket[1h])))"
      }]
    }
  ]
}
```

---

## Audit Logging

### Audit Events

| Event | Description |
|-------|-------------|
| `auth.success` | Successful authentication |
| `auth.failure` | Failed authentication |
| `tool.execute` | Tool execution |
| `tool.denied` | Tool access denied |
| `rate.limited` | Rate limit exceeded |
| `session.created` | New session |
| `session.destroyed` | Session ended |

### Audit Log Format

```json
{
  "@timestamp": "2025-12-13T12:00:00.000Z",
  "event_id": "550e8400-e29b-41d4-a716-446655440000",
  "event_type": "tool.execute",
  "actor": {
    "subject": "user@example.com",
    "roles": ["developer"],
    "ip": "192.168.1.100"
  },
  "action": "execute",
  "resource": "tool:github:create_issue",
  "outcome": "success",
  "duration_ms": 234,
  "request_id": "req_abc123",
  "trace_id": "abc123def456"
}
```

### Configuration

```yaml
audit:
  enabled: true
  
  outputs:
    - type: file
      path: /var/log/colloid/audit.log
    - type: elasticsearch
      url: https://es.example.com
      index: colloid-audit
  
  events:
    - auth.*
    - tool.*
    - rate.*
```

---

## Troubleshooting

### Debug Logging

```bash
# Enable debug logging
RUST_LOG=colloid=debug ./colloid --config config.yaml

# Trace specific component
RUST_LOG=colloid::handlers::mcp=trace ./colloid
```

### Common Issues

**No metrics appearing:**
```bash
# Check metrics endpoint
curl http://localhost:3001/metrics

# Verify Prometheus scrape config
```

**Traces not showing:**
```bash
# Check OTLP endpoint connectivity
curl -v http://otel-collector:4317

# Verify sampling ratio > 0
```

**High memory usage:**
```bash
# Check active sessions
curl http://localhost:3001/health | jq '.checks.sessions'

# Review session timeout settings
```

---

## See Also

- [Deployment Guide](DEPLOYMENT.md) - Monitoring setup
- [Configuration](CONFIGURATION.md) - Telemetry configuration
- [Observability Skill](../.claude/skills/observability.md) - Implementation details
