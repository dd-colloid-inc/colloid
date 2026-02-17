//! Metrics collection for MCP Call Inspection.
//!
//! Provides counters, histograms, and gauges for monitoring inspection activity.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

/// Inspection metrics collector.
pub struct InspectionMetrics {
    /// Total requests inspected
    pub requests_inspected: AtomicU64,
    /// Requests that passed inspection
    pub requests_passed: AtomicU64,
    /// Requests blocked by policy
    pub requests_blocked: AtomicU64,
    /// Requests rate limited
    pub requests_rate_limited: AtomicU64,
    /// Requests with redacted data
    pub requests_redacted: AtomicU64,
    /// Alerts triggered
    pub alerts_triggered: AtomicU64,
    /// Inspection errors
    pub errors: AtomicU64,
    /// Policy match counts
    policy_matches: Arc<RwLock<HashMap<String, u64>>>,
    /// Tool call counts
    tool_calls: Arc<RwLock<HashMap<String, u64>>>,
    /// User request counts
    user_requests: Arc<RwLock<HashMap<String, u64>>>,
    /// Latency histogram buckets (microseconds)
    latency_buckets: Arc<RwLock<LatencyHistogram>>,
    /// Start time for uptime calculation
    start_time: Instant,
}

impl Default for InspectionMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl InspectionMetrics {
    pub fn new() -> Self {
        Self {
            requests_inspected: AtomicU64::new(0),
            requests_passed: AtomicU64::new(0),
            requests_blocked: AtomicU64::new(0),
            requests_rate_limited: AtomicU64::new(0),
            requests_redacted: AtomicU64::new(0),
            alerts_triggered: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            policy_matches: Arc::new(RwLock::new(HashMap::new())),
            tool_calls: Arc::new(RwLock::new(HashMap::new())),
            user_requests: Arc::new(RwLock::new(HashMap::new())),
            latency_buckets: Arc::new(RwLock::new(LatencyHistogram::new())),
            start_time: Instant::now(),
        }
    }

    /// Record a request inspection.
    pub fn record_inspection(&self) {
        self.requests_inspected.fetch_add(1, Ordering::Relaxed);
    }

    /// Record a passed request.
    pub fn record_passed(&self) {
        self.requests_passed.fetch_add(1, Ordering::Relaxed);
    }

    /// Record a blocked request.
    pub fn record_blocked(&self) {
        self.requests_blocked.fetch_add(1, Ordering::Relaxed);
    }

    /// Record a rate-limited request.
    pub fn record_rate_limited(&self) {
        self.requests_rate_limited.fetch_add(1, Ordering::Relaxed);
    }

    /// Record a redacted request.
    pub fn record_redacted(&self) {
        self.requests_redacted.fetch_add(1, Ordering::Relaxed);
    }

    /// Record an alert trigger.
    pub fn record_alert(&self) {
        self.alerts_triggered.fetch_add(1, Ordering::Relaxed);
    }

    /// Record an error.
    pub fn record_error(&self) {
        self.errors.fetch_add(1, Ordering::Relaxed);
    }

    /// Record a policy match.
    pub async fn record_policy_match(&self, policy_name: &str) {
        let mut matches = self.policy_matches.write().await;
        *matches.entry(policy_name.to_string()).or_insert(0) += 1;
    }

    /// Record a tool call.
    pub async fn record_tool_call(&self, tool_name: &str) {
        let mut calls = self.tool_calls.write().await;
        *calls.entry(tool_name.to_string()).or_insert(0) += 1;
    }

    /// Record a user request.
    pub async fn record_user_request(&self, subject: &str) {
        let mut requests = self.user_requests.write().await;
        *requests.entry(subject.to_string()).or_insert(0) += 1;
    }

    /// Record inspection latency.
    pub async fn record_latency(&self, duration: Duration) {
        let mut histogram = self.latency_buckets.write().await;
        histogram.record(duration.as_micros() as u64);
    }

    /// Get total requests inspected.
    pub fn total_inspected(&self) -> u64 {
        self.requests_inspected.load(Ordering::Relaxed)
    }

    /// Get requests passed.
    pub fn total_passed(&self) -> u64 {
        self.requests_passed.load(Ordering::Relaxed)
    }

    /// Get requests blocked.
    pub fn total_blocked(&self) -> u64 {
        self.requests_blocked.load(Ordering::Relaxed)
    }

    /// Get requests rate limited.
    pub fn total_rate_limited(&self) -> u64 {
        self.requests_rate_limited.load(Ordering::Relaxed)
    }

    /// Get block rate (0.0 - 1.0).
    pub fn block_rate(&self) -> f64 {
        let total = self.total_inspected();
        if total == 0 {
            return 0.0;
        }
        self.total_blocked() as f64 / total as f64
    }

    /// Get policy match counts.
    pub async fn policy_matches(&self) -> HashMap<String, u64> {
        self.policy_matches.read().await.clone()
    }

    /// Get tool call counts.
    pub async fn tool_calls(&self) -> HashMap<String, u64> {
        self.tool_calls.read().await.clone()
    }

    /// Get user request counts.
    pub async fn user_requests(&self) -> HashMap<String, u64> {
        self.user_requests.read().await.clone()
    }

    /// Get latency percentiles.
    pub async fn latency_percentiles(&self) -> LatencyPercentiles {
        self.latency_buckets.read().await.percentiles()
    }

    /// Get uptime.
    pub fn uptime(&self) -> Duration {
        self.start_time.elapsed()
    }

    /// Get snapshot of all metrics.
    pub async fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            requests_inspected: self.total_inspected(),
            requests_passed: self.total_passed(),
            requests_blocked: self.total_blocked(),
            requests_rate_limited: self.total_rate_limited(),
            requests_redacted: self.requests_redacted.load(Ordering::Relaxed),
            alerts_triggered: self.alerts_triggered.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
            block_rate: self.block_rate(),
            policy_matches: self.policy_matches().await,
            tool_calls: self.tool_calls().await,
            user_requests: self.user_requests().await,
            latency: self.latency_percentiles().await,
            uptime_seconds: self.uptime().as_secs(),
        }
    }

    /// Export metrics in Prometheus format.
    pub async fn prometheus_export(&self) -> String {
        let snapshot = self.snapshot().await;
        let mut output = String::new();

        // Counters
        output.push_str(&format!(
            "# HELP colloid_inspection_requests_total Total requests inspected\n\
             # TYPE colloid_inspection_requests_total counter\n\
             colloid_inspection_requests_total {}\n\n",
            snapshot.requests_inspected
        ));

        output.push_str(&format!(
            "# HELP colloid_inspection_requests_passed Requests passed inspection\n\
             # TYPE colloid_inspection_requests_passed counter\n\
             colloid_inspection_requests_passed {}\n\n",
            snapshot.requests_passed
        ));

        output.push_str(&format!(
            "# HELP colloid_inspection_requests_blocked Requests blocked by policy\n\
             # TYPE colloid_inspection_requests_blocked counter\n\
             colloid_inspection_requests_blocked {}\n\n",
            snapshot.requests_blocked
        ));

        output.push_str(&format!(
            "# HELP colloid_inspection_requests_rate_limited Requests rate limited\n\
             # TYPE colloid_inspection_requests_rate_limited counter\n\
             colloid_inspection_requests_rate_limited {}\n\n",
            snapshot.requests_rate_limited
        ));

        output.push_str(&format!(
            "# HELP colloid_inspection_alerts_total Alerts triggered\n\
             # TYPE colloid_inspection_alerts_total counter\n\
             colloid_inspection_alerts_total {}\n\n",
            snapshot.alerts_triggered
        ));

        // Gauges
        output.push_str(&format!(
            "# HELP colloid_inspection_block_rate Current block rate\n\
             # TYPE colloid_inspection_block_rate gauge\n\
             colloid_inspection_block_rate {:.4}\n\n",
            snapshot.block_rate
        ));

        // Latency histogram
        output.push_str(
            "# HELP colloid_inspection_latency_seconds Inspection latency\n\
             # TYPE colloid_inspection_latency_seconds histogram\n",
        );
        output.push_str(&format!(
            "colloid_inspection_latency_seconds{{quantile=\"0.5\"}} {:.6}\n",
            snapshot.latency.p50 as f64 / 1_000_000.0
        ));
        output.push_str(&format!(
            "colloid_inspection_latency_seconds{{quantile=\"0.9\"}} {:.6}\n",
            snapshot.latency.p90 as f64 / 1_000_000.0
        ));
        output.push_str(&format!(
            "colloid_inspection_latency_seconds{{quantile=\"0.99\"}} {:.6}\n",
            snapshot.latency.p99 as f64 / 1_000_000.0
        ));
        output.push_str(&format!(
            "colloid_inspection_latency_seconds_count {}\n",
            snapshot.latency.count
        ));
        output.push_str(&format!(
            "colloid_inspection_latency_seconds_sum {:.6}\n\n",
            snapshot.latency.sum as f64 / 1_000_000.0
        ));

        // Policy matches
        output.push_str(
            "# HELP colloid_inspection_policy_matches_total Policy match counts\n\
             # TYPE colloid_inspection_policy_matches_total counter\n",
        );
        for (policy, count) in &snapshot.policy_matches {
            output.push_str(&format!(
                "colloid_inspection_policy_matches_total{{policy=\"{}\"}} {}\n",
                policy, count
            ));
        }
        output.push('\n');

        // Tool calls
        output.push_str(
            "# HELP colloid_inspection_tool_calls_total Tool call counts\n\
             # TYPE colloid_inspection_tool_calls_total counter\n",
        );
        for (tool, count) in &snapshot.tool_calls {
            output.push_str(&format!(
                "colloid_inspection_tool_calls_total{{tool=\"{}\"}} {}\n",
                tool, count
            ));
        }

        output
    }

    /// Reset all metrics.
    pub async fn reset(&self) {
        self.requests_inspected.store(0, Ordering::Relaxed);
        self.requests_passed.store(0, Ordering::Relaxed);
        self.requests_blocked.store(0, Ordering::Relaxed);
        self.requests_rate_limited.store(0, Ordering::Relaxed);
        self.requests_redacted.store(0, Ordering::Relaxed);
        self.alerts_triggered.store(0, Ordering::Relaxed);
        self.errors.store(0, Ordering::Relaxed);
        self.policy_matches.write().await.clear();
        self.tool_calls.write().await.clear();
        self.user_requests.write().await.clear();
        self.latency_buckets.write().await.reset();
    }
}

/// Snapshot of all metrics.
#[derive(Debug, Clone, serde::Serialize)]
pub struct MetricsSnapshot {
    pub requests_inspected: u64,
    pub requests_passed: u64,
    pub requests_blocked: u64,
    pub requests_rate_limited: u64,
    pub requests_redacted: u64,
    pub alerts_triggered: u64,
    pub errors: u64,
    pub block_rate: f64,
    pub policy_matches: HashMap<String, u64>,
    pub tool_calls: HashMap<String, u64>,
    pub user_requests: HashMap<String, u64>,
    pub latency: LatencyPercentiles,
    pub uptime_seconds: u64,
}

/// Latency percentiles.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct LatencyPercentiles {
    /// 50th percentile (median) in microseconds
    pub p50: u64,
    /// 90th percentile in microseconds
    pub p90: u64,
    /// 95th percentile in microseconds
    pub p95: u64,
    /// 99th percentile in microseconds
    pub p99: u64,
    /// Maximum latency in microseconds
    pub max: u64,
    /// Minimum latency in microseconds
    pub min: u64,
    /// Average latency in microseconds
    pub avg: u64,
    /// Total count
    pub count: u64,
    /// Sum of all latencies in microseconds
    pub sum: u64,
}

/// Fixed-bucket latency histogram.
///
/// Uses pre-defined bucket boundaries (in microseconds) for O(1) recording
/// and O(1) memory. Percentiles are approximate, computed from bucket counts.
struct LatencyHistogram {
    /// Bucket upper bounds in microseconds
    bucket_bounds: &'static [u64],
    /// Count per bucket (index matches bucket_bounds, last bucket is +Inf)
    bucket_counts: Vec<u64>,
    sum: u64,
    count: u64,
    max: u64,
    min: u64,
}

/// Default bucket boundaries in microseconds:
/// 100us, 250us, 500us, 1ms, 2.5ms, 5ms, 10ms, 25ms, 50ms, 100ms, 250ms, 500ms, 1s, 2.5s, 5s
const BUCKET_BOUNDS: &[u64] = &[
    100,       // 100us
    250,       // 250us
    500,       // 500us
    1_000,     // 1ms
    2_500,     // 2.5ms
    5_000,     // 5ms
    10_000,    // 10ms
    25_000,    // 25ms
    50_000,    // 50ms
    100_000,   // 100ms
    250_000,   // 250ms
    500_000,   // 500ms
    1_000_000, // 1s
    2_500_000, // 2.5s
    5_000_000, // 5s
];

impl LatencyHistogram {
    fn new() -> Self {
        Self {
            bucket_bounds: BUCKET_BOUNDS,
            // +1 for the +Inf bucket
            bucket_counts: vec![0; BUCKET_BOUNDS.len() + 1],
            sum: 0,
            count: 0,
            max: 0,
            min: u64::MAX,
        }
    }

    fn record(&mut self, value: u64) {
        // Find the first bucket whose bound >= value
        let bucket_idx = self
            .bucket_bounds
            .iter()
            .position(|&bound| value <= bound)
            .unwrap_or(self.bucket_bounds.len()); // +Inf bucket
        self.bucket_counts[bucket_idx] += 1;
        self.sum += value;
        self.count += 1;
        self.max = self.max.max(value);
        self.min = self.min.min(value);
    }

    fn percentiles(&self) -> LatencyPercentiles {
        if self.count == 0 {
            return LatencyPercentiles::default();
        }

        LatencyPercentiles {
            p50: self.percentile(50.0),
            p90: self.percentile(90.0),
            p95: self.percentile(95.0),
            p99: self.percentile(99.0),
            max: self.max,
            min: if self.min == u64::MAX { 0 } else { self.min },
            avg: self.sum / self.count,
            count: self.count,
            sum: self.sum,
        }
    }

    /// Approximate percentile from bucket counts using linear interpolation.
    fn percentile(&self, p: f64) -> u64 {
        let threshold = (p / 100.0 * self.count as f64).ceil() as u64;
        let mut cumulative: u64 = 0;

        for (i, &count) in self.bucket_counts.iter().enumerate() {
            cumulative += count;
            if cumulative >= threshold {
                // Return the upper bound of this bucket
                return if i < self.bucket_bounds.len() {
                    self.bucket_bounds[i]
                } else {
                    self.max // +Inf bucket: return the actual max
                };
            }
        }

        self.max
    }

    fn reset(&mut self) {
        self.bucket_counts.fill(0);
        self.sum = 0;
        self.count = 0;
        self.max = 0;
        self.min = u64::MAX;
    }
}

impl Default for LatencyHistogram {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_inspection_metrics() {
        let metrics = InspectionMetrics::new();

        // Record some metrics
        metrics.record_inspection();
        metrics.record_inspection();
        metrics.record_passed();
        metrics.record_blocked();
        metrics.record_rate_limited();
        metrics.record_alert();

        assert_eq!(metrics.total_inspected(), 2);
        assert_eq!(metrics.total_passed(), 1);
        assert_eq!(metrics.total_blocked(), 1);
        assert_eq!(metrics.total_rate_limited(), 1);

        // Block rate should be 0.5 (1 blocked out of 2)
        assert!((metrics.block_rate() - 0.5).abs() < 0.001);
    }

    #[tokio::test]
    async fn test_policy_and_tool_metrics() {
        let metrics = InspectionMetrics::new();

        metrics.record_policy_match("block-dangerous").await;
        metrics.record_policy_match("block-dangerous").await;
        metrics.record_policy_match("redact-secrets").await;

        metrics.record_tool_call("github:create_issue").await;
        metrics.record_tool_call("github:create_issue").await;
        metrics.record_tool_call("slack:send_message").await;

        let policy_matches = metrics.policy_matches().await;
        assert_eq!(policy_matches.get("block-dangerous"), Some(&2));
        assert_eq!(policy_matches.get("redact-secrets"), Some(&1));

        let tool_calls = metrics.tool_calls().await;
        assert_eq!(tool_calls.get("github:create_issue"), Some(&2));
        assert_eq!(tool_calls.get("slack:send_message"), Some(&1));
    }

    #[tokio::test]
    async fn test_latency_histogram() {
        let metrics = InspectionMetrics::new();

        // Record some latencies
        for i in 1..=100 {
            metrics.record_latency(Duration::from_micros(i * 100)).await;
        }

        let percentiles = metrics.latency_percentiles().await;

        assert_eq!(percentiles.count, 100);
        assert!(percentiles.p50 > 0);
        assert!(percentiles.p90 >= percentiles.p50);
        assert!(percentiles.p99 >= percentiles.p90);
    }

    #[tokio::test]
    async fn test_metrics_snapshot() {
        let metrics = InspectionMetrics::new();

        metrics.record_inspection();
        metrics.record_passed();
        metrics.record_policy_match("test-policy").await;
        metrics.record_tool_call("test:tool").await;
        metrics.record_latency(Duration::from_millis(10)).await;

        let snapshot = metrics.snapshot().await;

        assert_eq!(snapshot.requests_inspected, 1);
        assert_eq!(snapshot.requests_passed, 1);
        assert!(snapshot.policy_matches.contains_key("test-policy"));
        assert!(snapshot.tool_calls.contains_key("test:tool"));
    }

    #[tokio::test]
    async fn test_prometheus_export() {
        let metrics = InspectionMetrics::new();

        metrics.record_inspection();
        metrics.record_blocked();
        metrics.record_policy_match("test-policy").await;

        let export = metrics.prometheus_export().await;

        assert!(export.contains("colloid_inspection_requests_total"));
        assert!(export.contains("colloid_inspection_requests_blocked"));
        assert!(export.contains("colloid_inspection_policy_matches_total"));
    }

    #[tokio::test]
    async fn test_metrics_reset() {
        let metrics = InspectionMetrics::new();

        metrics.record_inspection();
        metrics.record_blocked();
        metrics.record_policy_match("test").await;

        assert_eq!(metrics.total_inspected(), 1);

        metrics.reset().await;

        assert_eq!(metrics.total_inspected(), 0);
        assert_eq!(metrics.total_blocked(), 0);
        assert!(metrics.policy_matches().await.is_empty());
    }
}
