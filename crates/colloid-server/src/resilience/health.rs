//! Server health checking.

use std::sync::Arc;
use std::time::Duration;

use dashmap::DashMap;
use serde::Serialize;
use tokio::sync::watch;

use crate::registry::ServerRegistry;

/// Health status.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

/// Health check result.
#[derive(Debug, Clone, Serialize)]
pub struct HealthCheck {
    pub status: HealthStatus,
    pub server_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
}

impl HealthCheck {
    pub fn healthy(server_id: &str) -> Self {
        Self {
            status: HealthStatus::Healthy,
            server_id: server_id.to_string(),
            message: None,
            latency_ms: None,
        }
    }

    pub fn healthy_with_latency(server_id: &str, latency_ms: u64) -> Self {
        Self {
            status: HealthStatus::Healthy,
            server_id: server_id.to_string(),
            message: None,
            latency_ms: Some(latency_ms),
        }
    }

    pub fn unhealthy(server_id: &str, message: &str) -> Self {
        Self {
            status: HealthStatus::Unhealthy,
            server_id: server_id.to_string(),
            message: Some(message.to_string()),
            latency_ms: None,
        }
    }

    pub fn degraded(server_id: &str, message: &str) -> Self {
        Self {
            status: HealthStatus::Degraded,
            server_id: server_id.to_string(),
            message: Some(message.to_string()),
            latency_ms: None,
        }
    }
}

/// Configuration for health checker.
#[derive(Debug, Clone)]
pub struct HealthCheckerConfig {
    /// Interval between health checks (default: 30s)
    pub check_interval: Duration,
    /// Timeout for individual health check (default: 5s)
    pub check_timeout: Duration,
    /// Number of consecutive failures before marking unhealthy (default: 3)
    pub failure_threshold: u32,
    /// Number of consecutive successes to recover from unhealthy (default: 2)
    pub recovery_threshold: u32,
}

impl Default for HealthCheckerConfig {
    fn default() -> Self {
        Self {
            check_interval: Duration::from_secs(30),
            check_timeout: Duration::from_secs(5),
            failure_threshold: 3,
            recovery_threshold: 2,
        }
    }
}

/// Server health state tracking.
#[derive(Debug, Clone)]
struct ServerHealthState {
    status: HealthStatus,
    consecutive_failures: u32,
    consecutive_successes: u32,
    last_check: Option<HealthCheck>,
}

impl Default for ServerHealthState {
    fn default() -> Self {
        Self {
            status: HealthStatus::Healthy,
            consecutive_failures: 0,
            consecutive_successes: 0,
            last_check: None,
        }
    }
}

/// Health checker that periodically checks server health.
pub struct HealthChecker {
    config: HealthCheckerConfig,
    states: DashMap<String, ServerHealthState>,
    shutdown_tx: Option<watch::Sender<bool>>,
}

impl HealthChecker {
    pub fn new(config: HealthCheckerConfig) -> Self {
        Self {
            config,
            states: DashMap::new(),
            shutdown_tx: None,
        }
    }

    /// Start the health checker background task.
    pub fn start(&mut self, registry: Arc<ServerRegistry>) -> tokio::task::JoinHandle<()> {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        self.shutdown_tx = Some(shutdown_tx);

        let config = self.config.clone();
        let states = self.states.clone();

        tokio::spawn(async move {
            Self::run_health_checks(registry, config, states, shutdown_rx).await;
        })
    }

    async fn run_health_checks(
        registry: Arc<ServerRegistry>,
        config: HealthCheckerConfig,
        states: DashMap<String, ServerHealthState>,
        mut shutdown_rx: watch::Receiver<bool>,
    ) {
        let mut interval = tokio::time::interval(config.check_interval);

        loop {
            tokio::select! {
                _ = interval.tick() => {
                    let server_ids = registry.list();

                    for server_id in server_ids {
                        let check_result = Self::check_server(&registry, &server_id, config.check_timeout).await;

                        // Update state
                        let mut state = states.entry(server_id.clone()).or_default();

                        match check_result.status {
                            HealthStatus::Healthy => {
                                state.consecutive_failures = 0;
                                state.consecutive_successes += 1;

                                if state.status == HealthStatus::Unhealthy
                                    && state.consecutive_successes >= config.recovery_threshold
                                {
                                    tracing::info!(server_id = %server_id, "Server recovered");
                                    state.status = HealthStatus::Healthy;
                                }
                            }
                            HealthStatus::Unhealthy | HealthStatus::Degraded => {
                                state.consecutive_successes = 0;
                                state.consecutive_failures += 1;

                                if state.status == HealthStatus::Healthy
                                    && state.consecutive_failures >= config.failure_threshold
                                {
                                    tracing::warn!(
                                        server_id = %server_id,
                                        failures = state.consecutive_failures,
                                        "Server marked unhealthy"
                                    );
                                    state.status = HealthStatus::Unhealthy;
                                }
                            }
                        }

                        state.last_check = Some(check_result);
                    }
                }
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        tracing::info!("Health checker shutting down");
                        break;
                    }
                }
            }
        }
    }

    async fn check_server(
        registry: &ServerRegistry,
        server_id: &str,
        timeout: Duration,
    ) -> HealthCheck {
        let start = std::time::Instant::now();

        let server = match registry.get(server_id) {
            Some(s) => s,
            None => return HealthCheck::unhealthy(server_id, "Server not found in registry"),
        };

        // Simple connectivity check - try to verify transport is connected
        let is_connected = server.transport.is_connected();
        let latency_ms = start.elapsed().as_millis() as u64;

        if is_connected {
            // If timeout is very fast, mark as degraded
            if latency_ms > timeout.as_millis() as u64 {
                HealthCheck::degraded(server_id, "Response slow")
            } else {
                HealthCheck::healthy_with_latency(server_id, latency_ms)
            }
        } else {
            HealthCheck::unhealthy(server_id, "Transport disconnected")
        }
    }

    /// Stop the health checker.
    pub fn stop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(true);
        }
    }

    /// Get current health status for a server.
    pub fn get_status(&self, server_id: &str) -> Option<HealthStatus> {
        self.states.get(server_id).map(|s| s.status)
    }

    /// Get last health check result for a server.
    pub fn get_last_check(&self, server_id: &str) -> Option<HealthCheck> {
        self.states
            .get(server_id)
            .and_then(|s| s.last_check.clone())
    }

    /// Get all server health statuses.
    pub fn get_all_statuses(&self) -> Vec<(String, HealthStatus)> {
        self.states
            .iter()
            .map(|entry| (entry.key().clone(), entry.status))
            .collect()
    }

    /// Check if a server is healthy.
    pub fn is_healthy(&self, server_id: &str) -> bool {
        self.get_status(server_id)
            .map(|s| s == HealthStatus::Healthy)
            .unwrap_or(true) // Unknown servers are considered healthy
    }
}

impl Default for HealthChecker {
    fn default() -> Self {
        Self::new(HealthCheckerConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_health_check_creation() {
        let healthy = HealthCheck::healthy("server1");
        assert_eq!(healthy.status, HealthStatus::Healthy);
        assert_eq!(healthy.server_id, "server1");
        assert!(healthy.message.is_none());

        let unhealthy = HealthCheck::unhealthy("server2", "Connection refused");
        assert_eq!(unhealthy.status, HealthStatus::Unhealthy);
        assert_eq!(unhealthy.message, Some("Connection refused".to_string()));

        let degraded = HealthCheck::degraded("server3", "High latency");
        assert_eq!(degraded.status, HealthStatus::Degraded);
    }

    #[test]
    fn test_health_check_with_latency() {
        let check = HealthCheck::healthy_with_latency("server1", 150);
        assert_eq!(check.latency_ms, Some(150));
    }

    #[test]
    fn test_health_checker_config_default() {
        let config = HealthCheckerConfig::default();
        assert_eq!(config.check_interval, Duration::from_secs(30));
        assert_eq!(config.check_timeout, Duration::from_secs(5));
        assert_eq!(config.failure_threshold, 3);
        assert_eq!(config.recovery_threshold, 2);
    }

    #[test]
    fn test_health_checker_is_healthy_unknown() {
        let checker = HealthChecker::default();
        // Unknown servers should be considered healthy
        assert!(checker.is_healthy("unknown_server"));
    }
}
