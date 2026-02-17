# Observability Skill

OpenTelemetry integration for Colloid. Use when implementing tracing, metrics, or logging.

> Related: [ARCHITECTURE.md](../../ARCHITECTURE.md) | [CLAUDE.md](../../CLAUDE.md)

## Quick Reference

| Component | Location | Purpose |
|-----------|----------|---------|
| Telemetry init | `colloid-admin/src/telemetry/mod.rs` | OTLP setup |
| Request metrics | `colloid-admin/src/telemetry/metrics.rs` | HTTP metrics |
| Span helpers | `colloid-admin/src/telemetry/tracing.rs` | Span creation |

## Configuration

```yaml
telemetry:
  service_name: "colloid"
  environment: "production"
  log_level: "info"

  traces:
    enabled: true
    endpoint: "http://otel-collector:4317"
    sampling_ratio: 0.1  # 10% in production

  metrics:
    enabled: true
    endpoint: "http://otel-collector:4317"
    export_interval: 15s
```

## Key Patterns

### Instrument Handler
```rust
#[tracing::instrument(
    skip(state, request),
    fields(
        otel.kind = "server",
        mcp.method = %request.method,
    )
)]
pub async fn handle_request(
    State(state): State<AppState>,
    request: JsonRpcRequest,
) -> Result<JsonRpcResponse> {
    // Handler code
}
```

### Record Metrics
```rust
let meter = global::meter("colloid");
let counter = meter.u64_counter("mcp.requests").init();
let histogram = meter.f64_histogram("mcp.latency").init();

counter.add(1, &[KeyValue::new("method", method)]);
histogram.record(duration.as_secs_f64(), &[]);
```

### Add Span Context
```rust
use tracing::{info_span, Instrument};

async move {
    // operation
}.instrument(info_span!("operation_name", key = value)).await
```

## Standard Metrics

| Metric | Type | Labels |
|--------|------|--------|
| `mcp_requests_total` | Counter | method, status |
| `mcp_request_duration_seconds` | Histogram | method |
| `mcp_active_sessions` | Gauge | - |
| `mcp_server_health` | Gauge | server_id |

## Standard Span Attributes

| Attribute | Description |
|-----------|-------------|
| `mcp.method` | JSON-RPC method name |
| `mcp.session_id` | Session identifier |
| `mcp.server_id` | Target server |
| `mcp.tool_name` | Tool being called |

## Audit Logger

`AuditLogger` uses `tokio::sync::mpsc` (bounded channel, capacity 1024) with `tokio::spawn` for async background processing. **Never use `std::sync::mpsc` or `std::thread::spawn` in async code.**

```rust
// AuditLogger::new() creates a tokio::spawn background task
let (sender, mut receiver) = tokio::sync::mpsc::channel::<AuditEvent>(1024);
tokio::spawn(async move {
    while let Some(event) = receiver.recv().await {
        // process events
    }
});

// Logging is non-blocking via try_send
audit.log_tool_call(&identity.subject, &tool_name, AuditOutcome::Success);
```

## Structured Logging

```rust
tracing::info!(
    target: "audit",
    subject = %identity.subject,
    tool = %tool_name,
    "Tool execution completed"
);
```

Log levels:
- `error`: Failures requiring attention
- `warn`: Degraded state, rate limits
- `info`: Requests, tool calls, sessions
- `debug`: Detailed flow
- `trace`: Wire-level data

## Prometheus Endpoint

```
GET /metrics
```

Returns standard Prometheus format for scraping.

## Checklist

- [ ] `tracing::instrument` on all handlers
- [ ] Metrics for request count, latency, errors
- [ ] Span context propagated to MCP servers
- [ ] Sensitive data excluded from spans/logs
- [ ] Sampling configured for production
