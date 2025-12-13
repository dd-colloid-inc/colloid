# Observability Skill

Expert knowledge for implementing observability in Colloid using OpenTelemetry.

> Related: [ARCHITECTURE.md](../../ARCHITECTURE.md#opentelemetry-integration) | [CLAUDE.md](../../CLAUDE.md#opentelemetry-integration) | [INDEX.md](../../INDEX.md)

## OpenTelemetry Setup

### Initialization
```rust
// colloid-admin/src/telemetry/mod.rs

use opentelemetry::{
    global,
    sdk::{trace, propagation::TraceContextPropagator, Resource},
    KeyValue,
};
use opentelemetry_otlp::WithExportConfig;
use tracing_opentelemetry::OpenTelemetryLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

pub fn init_telemetry(config: &TelemetryConfig) -> Result<()> {
    // Set global propagator for distributed tracing
    global::set_text_map_propagator(TraceContextPropagator::new());

    let resource = Resource::new(vec![
        KeyValue::new("service.name", config.service_name.clone()),
        KeyValue::new("service.version", env!("CARGO_PKG_VERSION")),
        KeyValue::new("deployment.environment", config.environment.clone()),
    ]);

    // Initialize traces
    let tracer = if config.traces.enabled {
        Some(init_tracer(&config.traces, resource.clone())?)
    } else {
        None
    };

    // Initialize metrics
    if config.metrics.enabled {
        init_metrics(&config.metrics, resource.clone())?;
    }

    // Build subscriber
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(&config.log_level));

    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_target(true)
        .with_file(true)
        .with_line_number(true);

    let subscriber = tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt_layer);

    if let Some(tracer) = tracer {
        subscriber
            .with(OpenTelemetryLayer::new(tracer))
            .init();
    } else {
        subscriber.init();
    }

    Ok(())
}

fn init_tracer(config: &TracesConfig, resource: Resource) -> Result<impl Tracer> {
    opentelemetry_otlp::new_pipeline()
        .tracing()
        .with_exporter(
            opentelemetry_otlp::new_exporter()
                .tonic()
                .with_endpoint(&config.endpoint)
                .with_timeout(Duration::from_secs(10)),
        )
        .with_trace_config(
            trace::config()
                .with_resource(resource)
                .with_sampler(trace::Sampler::TraceIdRatioBased(config.sampling_ratio)),
        )
        .install_batch(opentelemetry::runtime::Tokio)
}

fn init_metrics(config: &MetricsConfig, resource: Resource) -> Result<()> {
    let meter_provider = opentelemetry_otlp::new_pipeline()
        .metrics(opentelemetry::runtime::Tokio)
        .with_exporter(
            opentelemetry_otlp::new_exporter()
                .tonic()
                .with_endpoint(&config.endpoint),
        )
        .with_resource(resource)
        .with_period(config.export_interval)
        .build()?;

    global::set_meter_provider(meter_provider);
    Ok(())
}

pub fn shutdown_telemetry() {
    opentelemetry::global::shutdown_tracer_provider();
}
```

### Configuration
```yaml
# config/gateway.yaml
telemetry:
  service_name: "colloid"
  environment: "production"
  log_level: "info"

  traces:
    enabled: true
    endpoint: "http://otel-collector:4317"
    sampling_ratio: 1.0  # 100% in dev, lower in prod

  metrics:
    enabled: true
    endpoint: "http://otel-collector:4317"
    export_interval: 15s

  logs:
    enabled: true
    endpoint: "http://otel-collector:4317"
```

## Instrumented Code

### Request Handler
```rust
use tracing::{info, instrument, Span};
use opentelemetry::{global, KeyValue};

#[instrument(
    name = "mcp.request",
    skip(state, request),
    fields(
        otel.kind = "server",
        mcp.method = %request.method,
        mcp.session_id = %session_id,
        mcp.request_id = %request.id.as_ref().map(|id| id.to_string()).unwrap_or_default(),
    )
)]
pub async fn handle_mcp_request(
    State(state): State<AppState>,
    session_id: &str,
    request: JsonRpcRequest,
) -> Result<JsonRpcResponse> {
    // Get meter for metrics
    let meter = global::meter("colloid");
    let request_counter = meter.u64_counter("mcp.requests.total").init();
    let request_duration = meter.f64_histogram("mcp.request.duration_seconds").init();

    let start = Instant::now();

    info!("Processing MCP request");

    let result = state.gateway.handle_request(session_id, request.clone()).await;

    // Record metrics
    let status = if result.is_ok() { "success" } else { "error" };
    let labels = [
        KeyValue::new("method", request.method.clone()),
        KeyValue::new("status", status),
    ];

    request_counter.add(1, &labels);
    request_duration.record(start.elapsed().as_secs_f64(), &labels);

    // Record result in span
    match &result {
        Ok(response) => {
            Span::current().record("otel.status_code", "OK");
            if response.error.is_some() {
                Span::current().record("mcp.has_error", true);
            }
        }
        Err(e) => {
            Span::current().record("otel.status_code", "ERROR");
            Span::current().record("error.message", e.to_string().as_str());
        }
    }

    result
}
```

### Tool Call Instrumentation
```rust
#[instrument(
    name = "mcp.tool.call",
    skip(self, args),
    fields(
        mcp.tool.name = %tool_name,
        mcp.tool.server_id,
    )
)]
pub async fn call_tool(&self, tool_name: &str, args: Value) -> Result<ToolResult> {
    let (server_id, original_name) = self.tool_router.parse_tool_name(tool_name)?;

    // Record server_id in span
    Span::current().record("mcp.tool.server_id", server_id.as_str());

    // Get metrics
    let meter = global::meter("colloid");
    let tool_calls = meter.u64_counter("mcp.tool.calls.total").init();
    let tool_duration = meter.f64_histogram("mcp.tool.duration_seconds").init();

    let start = Instant::now();

    let result = self.execute_tool(server_id, original_name, args).await;

    // Record metrics
    let status = if result.is_ok() { "success" } else { "error" };
    let labels = [
        KeyValue::new("server_id", server_id.to_string()),
        KeyValue::new("tool_name", tool_name.to_string()),
        KeyValue::new("status", status),
    ];

    tool_calls.add(1, &labels);
    tool_duration.record(start.elapsed().as_secs_f64(), &labels);

    result
}
```

### Context Propagation
```rust
use opentelemetry::propagation::{Extractor, Injector, TextMapPropagator};
use opentelemetry::global;

struct HeaderExtractor<'a>(&'a HeaderMap);

impl<'a> Extractor for HeaderExtractor<'a> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|v| v.to_str().ok())
    }

    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(|k| k.as_str()).collect()
    }
}

struct HeaderInjector<'a>(&'a mut HeaderMap);

impl<'a> Injector for HeaderInjector<'a> {
    fn set(&mut self, key: &str, value: String) {
        if let Ok(name) = HeaderName::from_str(key) {
            if let Ok(val) = HeaderValue::from_str(&value) {
                self.0.insert(name, val);
            }
        }
    }
}

// Extract trace context from incoming request
pub fn extract_context(headers: &HeaderMap) -> Context {
    let propagator = global::get_text_map_propagator(|p| p);
    propagator.extract(&HeaderExtractor(headers))
}

// Inject trace context into outgoing request
pub fn inject_context(cx: &Context, headers: &mut HeaderMap) {
    let propagator = global::get_text_map_propagator(|p| p);
    propagator.inject_context(cx, &mut HeaderInjector(headers))
}
```

## Prometheus-Compatible Metrics

For environments that prefer Prometheus scraping:

```rust
// colloid-admin/src/telemetry/prometheus.rs

use prometheus_client::{
    encoding::text::encode,
    metrics::{counter::Counter, family::Family, gauge::Gauge, histogram::Histogram},
    registry::Registry,
};

pub struct Metrics {
    pub registry: Registry,

    // Request metrics
    pub requests_total: Family<RequestLabels, Counter>,
    pub request_duration: Family<RequestLabels, Histogram>,

    // Connection metrics
    pub active_sessions: Gauge,
    pub active_server_connections: Family<ServerLabels, Gauge>,

    // Tool metrics
    pub tool_calls_total: Family<ToolLabels, Counter>,
    pub tool_call_duration: Family<ToolLabels, Histogram>,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct RequestLabels {
    pub method: String,
    pub status: String,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct ServerLabels {
    pub server_id: String,
    pub runtime: String,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct ToolLabels {
    pub server_id: String,
    pub tool_name: String,
    pub status: String,
}

impl Metrics {
    pub fn new() -> Self {
        let mut registry = Registry::default();

        let requests_total = Family::default();
        registry.register(
            "mcp_gateway_requests",
            "Total MCP requests",
            requests_total.clone(),
        );

        let request_duration = Family::new_with_constructor(|| {
            Histogram::new([0.001, 0.005, 0.01, 0.05, 0.1, 0.5, 1.0, 5.0].into_iter())
        });
        registry.register(
            "mcp_gateway_request_duration_seconds",
            "Request duration",
            request_duration.clone(),
        );

        let active_sessions = Gauge::default();
        registry.register(
            "mcp_gateway_active_sessions",
            "Active client sessions",
            active_sessions.clone(),
        );

        let active_server_connections = Family::default();
        registry.register(
            "mcp_gateway_server_connections",
            "Active server connections",
            active_server_connections.clone(),
        );

        let tool_calls_total = Family::default();
        registry.register(
            "mcp_gateway_tool_calls",
            "Total tool calls",
            tool_calls_total.clone(),
        );

        let tool_call_duration = Family::new_with_constructor(|| {
            Histogram::new([0.01, 0.05, 0.1, 0.5, 1.0, 5.0, 10.0, 30.0].into_iter())
        });
        registry.register(
            "mcp_gateway_tool_call_duration_seconds",
            "Tool call duration",
            tool_call_duration.clone(),
        );

        Self {
            registry,
            requests_total,
            request_duration,
            active_sessions,
            active_server_connections,
            tool_calls_total,
            tool_call_duration,
        }
    }

    pub fn encode(&self) -> String {
        let mut buffer = String::new();
        encode(&mut buffer, &self.registry).unwrap();
        buffer
    }
}
```

### Recording Metrics
```rust
impl Gateway {
    pub async fn handle_request(&self, request: JsonRpcRequest) -> Result<JsonRpcResponse> {
        let start = Instant::now();
        let method = request.method.clone();

        let result = self.process_request(request).await;

        // Record metrics
        let status = if result.is_ok() { "success" } else { "error" };
        let labels = RequestLabels {
            method: method.clone(),
            status: status.to_string(),
        };

        self.metrics.requests_total.get_or_create(&labels).inc();
        self.metrics.request_duration
            .get_or_create(&labels)
            .observe(start.elapsed().as_secs_f64());

        result
    }

    pub async fn call_tool(&self, tool_name: &str, args: Value) -> Result<ToolResult> {
        let start = Instant::now();
        let (server_id, _) = self.tool_router.parse_tool_name(tool_name)?;

        let result = self.execute_tool(tool_name, args).await;

        // Record tool metrics
        let status = if result.is_ok() { "success" } else { "error" };
        let labels = ToolLabels {
            server_id: server_id.to_string(),
            tool_name: tool_name.to_string(),
            status: status.to_string(),
        };

        self.metrics.tool_calls_total.get_or_create(&labels).inc();
        self.metrics.tool_call_duration
            .get_or_create(&labels)
            .observe(start.elapsed().as_secs_f64());

        result
    }
}
```

### Metrics Endpoint
```rust
// colloid/src/handlers/metrics.rs

use axum::{response::IntoResponse, http::header};

pub async fn metrics_handler(
    State(metrics): State<Arc<Metrics>>,
) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; version=0.0.4")],
        metrics.encode(),
    )
}
```

## Structured Logging

### Tracing Setup
```rust
// colloid/src/main.rs

use tracing_subscriber::{
    fmt,
    layer::SubscriberExt,
    util::SubscriberInitExt,
    EnvFilter,
};

pub fn init_logging(config: &LogConfig) {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(&config.level));

    let fmt_layer = match config.format {
        LogFormat::Json => fmt::layer()
            .json()
            .with_target(true)
            .with_file(true)
            .with_line_number(true)
            .boxed(),
        LogFormat::Pretty => fmt::layer()
            .pretty()
            .boxed(),
    };

    tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt_layer)
        .init();
}
```

### Structured Log Fields
```rust
use tracing::{info, warn, error, instrument, Span};

#[instrument(
    skip(self, request),
    fields(
        request_id = %request_id,
        method = %request.method,
        session_id = %session.id,
    )
)]
pub async fn handle_request(
    &self,
    request_id: &str,
    session: &Session,
    request: JsonRpcRequest,
) -> Result<JsonRpcResponse> {
    info!("Processing MCP request");

    let result = self.process(request).await;

    match &result {
        Ok(response) => {
            info!(has_error = response.error.is_some(), "Request completed");
        }
        Err(e) => {
            error!(error = %e, "Request failed");
        }
    }

    result
}

#[instrument(skip(self, args), fields(tool = %tool_name, server_id))]
pub async fn call_tool(&self, tool_name: &str, args: Value) -> Result<ToolResult> {
    let (server_id, _) = self.tool_router.parse_tool_name(tool_name)?;

    // Record dynamic field
    Span::current().record("server_id", server_id.as_str());

    info!("Executing tool");

    let result = self.execute(tool_name, args).await;

    match &result {
        Ok(_) => info!("Tool execution succeeded"),
        Err(e) => warn!(error = %e, "Tool execution failed"),
    }

    result
}
```

### Request Context Propagation
```rust
use uuid::Uuid;

pub struct RequestContext {
    pub request_id: String,
    pub session_id: Option<String>,
    pub identity: Option<Identity>,
    pub client_ip: Option<IpAddr>,
}

impl RequestContext {
    pub fn new() -> Self {
        Self {
            request_id: Uuid::new_v4().to_string(),
            session_id: None,
            identity: None,
            client_ip: None,
        }
    }
}

// Middleware to create request context
pub async fn request_context_middleware(
    mut request: Request,
    next: Next,
) -> Response {
    let request_id = request
        .headers()
        .get("X-Request-ID")
        .and_then(|v| v.to_str().ok())
        .map(String::from)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let client_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip());

    let ctx = RequestContext {
        request_id: request_id.clone(),
        client_ip,
        ..Default::default()
    };

    request.extensions_mut().insert(ctx);

    // Add request ID to response
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        "X-Request-ID",
        request_id.parse().unwrap(),
    );

    response
}
```

## Health Checks

### Health Check Types
```rust
// colloid-server/src/health/mod.rs

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: HealthStatus,
    pub version: String,
    pub uptime_seconds: u64,
    pub checks: HashMap<String, CheckResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Serialize)]
pub struct CheckResult {
    pub status: HealthStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
}
```

### Health Checker
```rust
pub struct HealthChecker {
    checks: Vec<Arc<dyn HealthCheck>>,
    start_time: Instant,
}

#[async_trait]
pub trait HealthCheck: Send + Sync {
    fn name(&self) -> &str;
    async fn check(&self) -> CheckResult;
}

impl HealthChecker {
    pub fn new() -> Self {
        Self {
            checks: Vec::new(),
            start_time: Instant::now(),
        }
    }

    pub fn add_check(&mut self, check: Arc<dyn HealthCheck>) {
        self.checks.push(check);
    }

    pub async fn check(&self) -> HealthResponse {
        let mut results = HashMap::new();
        let mut overall = HealthStatus::Healthy;

        for check in &self.checks {
            let result = check.check().await;

            match result.status {
                HealthStatus::Unhealthy => overall = HealthStatus::Unhealthy,
                HealthStatus::Degraded if matches!(overall, HealthStatus::Healthy) => {
                    overall = HealthStatus::Degraded;
                }
                _ => {}
            }

            results.insert(check.name().to_string(), result);
        }

        HealthResponse {
            status: overall,
            version: env!("CARGO_PKG_VERSION").to_string(),
            uptime_seconds: self.start_time.elapsed().as_secs(),
            checks: results,
        }
    }
}
```

### Server Health Check
```rust
pub struct ServerPoolHealthCheck {
    registry: Arc<ServerRegistry>,
}

#[async_trait]
impl HealthCheck for ServerPoolHealthCheck {
    fn name(&self) -> &str {
        "server_pool"
    }

    async fn check(&self) -> CheckResult {
        let servers = self.registry.list_servers().await;
        let mut healthy = 0;
        let mut total = 0;

        for server in servers {
            total += 1;
            if self.registry.is_healthy(&server.id).await {
                healthy += 1;
            }
        }

        let status = if healthy == total {
            HealthStatus::Healthy
        } else if healthy > 0 {
            HealthStatus::Degraded
        } else {
            HealthStatus::Unhealthy
        };

        CheckResult {
            status,
            message: Some(format!("{}/{} servers healthy", healthy, total)),
            latency_ms: None,
        }
    }
}
```

### Health Endpoints
```rust
// colloid/src/handlers/health.rs

pub async fn health_handler(
    State(health): State<Arc<HealthChecker>>,
) -> impl IntoResponse {
    let response = health.check().await;
    let status_code = match response.status {
        HealthStatus::Healthy => StatusCode::OK,
        HealthStatus::Degraded => StatusCode::OK,
        HealthStatus::Unhealthy => StatusCode::SERVICE_UNAVAILABLE,
    };

    (status_code, Json(response))
}

pub async fn ready_handler(
    State(health): State<Arc<HealthChecker>>,
) -> impl IntoResponse {
    let response = health.check().await;

    match response.status {
        HealthStatus::Healthy | HealthStatus::Degraded => StatusCode::OK,
        HealthStatus::Unhealthy => StatusCode::SERVICE_UNAVAILABLE,
    }
}
```

## Example Prometheus Queries

```promql
# Request rate
rate(mcp_gateway_requests_total[5m])

# Error rate
sum(rate(mcp_gateway_requests_total{status="error"}[5m]))
/ sum(rate(mcp_gateway_requests_total[5m]))

# P95 latency
histogram_quantile(0.95, rate(mcp_gateway_request_duration_seconds_bucket[5m]))

# Active sessions
mcp_gateway_active_sessions

# Tool call rate by server
sum by (server_id) (rate(mcp_gateway_tool_calls_total[5m]))

# Slowest tools
topk(10, histogram_quantile(0.95, rate(mcp_gateway_tool_call_duration_seconds_bucket[5m])))
```

## Grafana Dashboard

```json
{
  "title": "MCP Gateway",
  "panels": [
    {
      "title": "Request Rate",
      "type": "graph",
      "targets": [{
        "expr": "sum(rate(mcp_gateway_requests_total[5m]))",
        "legendFormat": "req/s"
      }]
    },
    {
      "title": "Error Rate",
      "type": "gauge",
      "targets": [{
        "expr": "sum(rate(mcp_gateway_requests_total{status=\"error\"}[5m])) / sum(rate(mcp_gateway_requests_total[5m])) * 100"
      }]
    },
    {
      "title": "Latency",
      "type": "graph",
      "targets": [
        {"expr": "histogram_quantile(0.50, rate(mcp_gateway_request_duration_seconds_bucket[5m]))", "legendFormat": "p50"},
        {"expr": "histogram_quantile(0.95, rate(mcp_gateway_request_duration_seconds_bucket[5m]))", "legendFormat": "p95"},
        {"expr": "histogram_quantile(0.99, rate(mcp_gateway_request_duration_seconds_bucket[5m]))", "legendFormat": "p99"}
      ]
    },
    {
      "title": "Active Sessions",
      "type": "stat",
      "targets": [{
        "expr": "mcp_gateway_active_sessions"
      }]
    }
  ]
}
```

## Log Queries (if using Loki)

```logql
# Errors in last hour
{app="colloid"} |= "error" | json

# Slow tool calls
{app="colloid"} | json | duration > 1s

# Requests by user
{app="colloid"} | json | line_format "{{.actor_subject}}"
```
