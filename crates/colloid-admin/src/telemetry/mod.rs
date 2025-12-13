//! OpenTelemetry integration for Colloid.
//!
//! Provides tracing, metrics, and instrumentation for MCP operations.

use opentelemetry::trace::TracerProvider;
use opentelemetry::KeyValue;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::{runtime, trace as sdktrace, Resource};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use tracing_opentelemetry::OpenTelemetryLayer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

// Global metrics counters
static REQUESTS_TOTAL: AtomicU64 = AtomicU64::new(0);
static REQUESTS_SUCCESS: AtomicU64 = AtomicU64::new(0);
static REQUESTS_ERROR: AtomicU64 = AtomicU64::new(0);
static TOOL_CALLS_TOTAL: AtomicU64 = AtomicU64::new(0);
static RATE_LIMIT_REJECTIONS: AtomicU64 = AtomicU64::new(0);

/// Increment request counter.
pub fn inc_requests_total() {
    REQUESTS_TOTAL.fetch_add(1, Ordering::Relaxed);
}

/// Increment success counter.
pub fn inc_requests_success() {
    REQUESTS_SUCCESS.fetch_add(1, Ordering::Relaxed);
}

/// Increment error counter.
pub fn inc_requests_error() {
    REQUESTS_ERROR.fetch_add(1, Ordering::Relaxed);
}

/// Increment tool calls counter.
pub fn inc_tool_calls() {
    TOOL_CALLS_TOTAL.fetch_add(1, Ordering::Relaxed);
}

/// Increment rate limit rejections counter.
pub fn inc_rate_limit_rejections() {
    RATE_LIMIT_REJECTIONS.fetch_add(1, Ordering::Relaxed);
}

/// Get Prometheus-formatted metrics output.
pub fn get_metrics_output() -> String {
    format!(
        r#"# HELP colloid_requests_total Total number of MCP requests
# TYPE colloid_requests_total counter
colloid_requests_total {}

# HELP colloid_requests_success_total Total successful requests
# TYPE colloid_requests_success_total counter
colloid_requests_success_total {}

# HELP colloid_requests_error_total Total failed requests
# TYPE colloid_requests_error_total counter
colloid_requests_error_total {}

# HELP colloid_tool_calls_total Total tool executions
# TYPE colloid_tool_calls_total counter
colloid_tool_calls_total {}

# HELP colloid_rate_limit_rejections_total Total rate limit rejections
# TYPE colloid_rate_limit_rejections_total counter
colloid_rate_limit_rejections_total {}
"#,
        REQUESTS_TOTAL.load(Ordering::Relaxed),
        REQUESTS_SUCCESS.load(Ordering::Relaxed),
        REQUESTS_ERROR.load(Ordering::Relaxed),
        TOOL_CALLS_TOTAL.load(Ordering::Relaxed),
        RATE_LIMIT_REJECTIONS.load(Ordering::Relaxed),
    )
}

/// Configuration for OpenTelemetry.
#[derive(Debug, Clone)]
pub struct TelemetryConfig {
    /// Service name for traces.
    pub service_name: String,
    /// Service version.
    pub service_version: String,
    /// OTLP endpoint (e.g., "http://localhost:4317").
    pub otlp_endpoint: Option<String>,
    /// Enable tracing.
    pub tracing_enabled: bool,
    /// Sampling ratio (0.0 to 1.0)
    pub sampling_ratio: f64,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            service_name: "colloid".to_string(),
            service_version: env!("CARGO_PKG_VERSION").to_string(),
            otlp_endpoint: None,
            tracing_enabled: false,
            sampling_ratio: 1.0,
        }
    }
}

/// Initialize OpenTelemetry with OTLP exporter.
pub fn init_telemetry(config: &TelemetryConfig) -> Result<(), Box<dyn std::error::Error>> {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    if config.tracing_enabled {
        if let Some(endpoint) = &config.otlp_endpoint {
            let exporter = opentelemetry_otlp::SpanExporter::builder()
                .with_tonic()
                .with_endpoint(endpoint)
                .build()?;

            let resource = Resource::new(vec![
                KeyValue::new("service.name", config.service_name.clone()),
                KeyValue::new("service.version", config.service_version.clone()),
            ]);

            let sampler = sdktrace::Sampler::TraceIdRatioBased(config.sampling_ratio);

            let provider = sdktrace::TracerProvider::builder()
                .with_batch_exporter(exporter, runtime::Tokio)
                .with_resource(resource)
                .with_sampler(sampler)
                .build();

            let tracer = provider.tracer("colloid");
            let otel_layer = OpenTelemetryLayer::new(tracer);

            tracing_subscriber::registry()
                .with(env_filter)
                .with(tracing_subscriber::fmt::layer())
                .with(otel_layer)
                .init();

            tracing::info!(
                service = %config.service_name,
                endpoint = %endpoint,
                "OpenTelemetry initialized"
            );

            return Ok(());
        }
    }

    // Fallback to standard tracing
    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer())
        .init();

    Ok(())
}

/// Shutdown OpenTelemetry provider.
pub fn shutdown_telemetry() {
    opentelemetry::global::shutdown_tracer_provider();
}

/// MCP request metrics.
#[derive(Debug, Clone)]
pub struct RequestMetrics {
    /// Start time of the request
    start_time: Instant,
    /// Method being called
    method: String,
    /// User subject
    subject: Option<String>,
    /// Server ID (for routed requests)
    server_id: Option<String>,
}

impl RequestMetrics {
    /// Start tracking a new request.
    pub fn start(method: &str) -> Self {
        Self {
            start_time: Instant::now(),
            method: method.to_string(),
            subject: None,
            server_id: None,
        }
    }

    /// Set the user subject.
    pub fn with_subject(mut self, subject: &str) -> Self {
        self.subject = Some(subject.to_string());
        self
    }

    /// Set the target server ID.
    pub fn with_server(mut self, server_id: &str) -> Self {
        self.server_id = Some(server_id.to_string());
        self
    }

    /// Record successful completion.
    pub fn record_success(self) {
        let duration_ms = self.start_time.elapsed().as_millis() as u64;

        tracing::info!(
            method = %self.method,
            subject = self.subject.as_deref().unwrap_or("unknown"),
            server_id = self.server_id.as_deref().unwrap_or("none"),
            duration_ms = duration_ms,
            status = "success",
            "MCP request completed"
        );
    }

    /// Record failure.
    pub fn record_failure(self, error_code: i32, error_message: &str) {
        let duration_ms = self.start_time.elapsed().as_millis() as u64;

        tracing::warn!(
            method = %self.method,
            subject = self.subject.as_deref().unwrap_or("unknown"),
            server_id = self.server_id.as_deref().unwrap_or("none"),
            duration_ms = duration_ms,
            error_code = error_code,
            error_message = %error_message,
            status = "failure",
            "MCP request failed"
        );
    }

    /// Get elapsed duration in milliseconds.
    pub fn elapsed_ms(&self) -> u64 {
        self.start_time.elapsed().as_millis() as u64
    }
}

/// Circuit breaker metrics.
pub struct CircuitBreakerMetrics;

impl CircuitBreakerMetrics {
    /// Record circuit state change.
    pub fn record_state_change(server_id: &str, old_state: &str, new_state: &str) {
        tracing::info!(
            server_id = %server_id,
            old_state = %old_state,
            new_state = %new_state,
            "Circuit breaker state changed"
        );
    }

    /// Record circuit breaker rejection.
    pub fn record_rejection(server_id: &str) {
        tracing::warn!(
            server_id = %server_id,
            "Request rejected by circuit breaker"
        );
    }
}

/// Rate limiter metrics.
pub struct RateLimiterMetrics;

impl RateLimiterMetrics {
    /// Record rate limit check.
    pub fn record_check(subject: &str, allowed: bool) {
        if !allowed {
            tracing::warn!(
                subject = %subject,
                "Rate limit exceeded"
            );
        }
    }

    /// Record rate limit rejection.
    pub fn record_rejection(subject: &str) {
        tracing::warn!(
            subject = %subject,
            "Request rejected due to rate limit"
        );
    }
}

/// Health check metrics.
pub struct HealthCheckMetrics;

impl HealthCheckMetrics {
    /// Record health check result.
    pub fn record_check(server_id: &str, status: &str, latency_ms: Option<u64>) {
        match status {
            "healthy" => {
                tracing::debug!(
                    server_id = %server_id,
                    status = %status,
                    latency_ms = latency_ms.unwrap_or(0),
                    "Health check completed"
                );
            }
            "unhealthy" | "degraded" => {
                tracing::warn!(
                    server_id = %server_id,
                    status = %status,
                    latency_ms = latency_ms.unwrap_or(0),
                    "Health check detected issue"
                );
            }
            _ => {
                tracing::debug!(
                    server_id = %server_id,
                    status = %status,
                    "Health check completed"
                );
            }
        }
    }

    /// Record server recovery.
    pub fn record_recovery(server_id: &str) {
        tracing::info!(
            server_id = %server_id,
            "Server recovered"
        );
    }

    /// Record server marked unhealthy.
    pub fn record_unhealthy(server_id: &str, consecutive_failures: u32) {
        tracing::warn!(
            server_id = %server_id,
            consecutive_failures = consecutive_failures,
            "Server marked unhealthy"
        );
    }
}

/// Span builder for creating traced operations.
pub struct SpanBuilder {
    name: String,
    attributes: Vec<(String, String)>,
}

impl SpanBuilder {
    /// Create a new span builder.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            attributes: Vec::new(),
        }
    }

    /// Add an attribute to the span.
    pub fn with_attribute(mut self, key: &str, value: &str) -> Self {
        self.attributes.push((key.to_string(), value.to_string()));
        self
    }

    /// Execute a closure within the span.
    pub fn execute<F, T>(self, f: F) -> T
    where
        F: FnOnce() -> T,
    {
        let span = tracing::info_span!(
            "mcp.operation",
            otel.name = %self.name,
        );

        let _guard = span.enter();

        for (key, value) in &self.attributes {
            tracing::Span::current().record(key.as_str(), value.as_str());
        }

        f()
    }

    /// Execute an async closure within the span.
    pub async fn execute_async<F, Fut, T>(self, f: F) -> T
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = T>,
    {
        let span = tracing::info_span!(
            "mcp.operation",
            otel.name = %self.name,
        );

        async move {
            let _guard = span.enter();

            for (key, value) in &self.attributes {
                tracing::Span::current().record(key.as_str(), value.as_str());
            }

            f().await
        }
        .await
    }
}

/// Macro for instrumenting MCP handlers.
#[macro_export]
macro_rules! instrument_mcp {
    ($method:expr, $subject:expr, $body:expr) => {{
        let metrics = $crate::telemetry::RequestMetrics::start($method).with_subject($subject);

        let result = $body;

        if result.error.is_some() {
            let error = result.error.as_ref().unwrap();
            metrics.record_failure(error.code, &error.message);
        } else {
            metrics.record_success();
        }

        result
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_telemetry_config_default() {
        let config = TelemetryConfig::default();
        assert_eq!(config.service_name, "colloid");
        assert!(!config.tracing_enabled);
        assert_eq!(config.sampling_ratio, 1.0);
    }

    #[test]
    fn test_request_metrics() {
        let metrics = RequestMetrics::start("tools/call")
            .with_subject("user@example.com")
            .with_server("github");

        assert!(metrics.elapsed_ms() < 100); // Should be very fast

        // This would normally log, but we just verify it doesn't panic
        metrics.record_success();
    }

    #[test]
    fn test_request_metrics_failure() {
        let metrics = RequestMetrics::start("tools/call").with_subject("user@example.com");

        // This would normally log, but we just verify it doesn't panic
        metrics.record_failure(-32603, "Internal error");
    }

    #[test]
    fn test_span_builder() {
        let result = SpanBuilder::new("test_operation")
            .with_attribute("user", "test")
            .with_attribute("server", "github")
            .execute(|| 42);

        assert_eq!(result, 42);
    }
}
