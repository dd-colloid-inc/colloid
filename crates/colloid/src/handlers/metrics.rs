//! Prometheus metrics endpoint.

use axum::response::IntoResponse;
use colloid_admin::get_metrics_output;

/// GET /metrics - Prometheus metrics endpoint.
pub async fn metrics_handler() -> impl IntoResponse {
    get_metrics_output()
}
