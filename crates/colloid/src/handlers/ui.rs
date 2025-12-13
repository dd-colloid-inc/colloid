//! Web UI handler.

use axum::response::{Html, IntoResponse};

const INDEX_HTML: &str = include_str!("../../static/index.html");

/// Serve the Web UI dashboard.
pub async fn ui_handler() -> impl IntoResponse {
    Html(INDEX_HTML)
}
