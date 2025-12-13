//! API version middleware.

use axum::{
    extract::Request,
    http::{header::HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::API_VERSION;

/// Header name for API version.
pub const API_VERSION_HEADER: &str = "X-API-Version";

/// Extract API version from request header or default to current.
pub async fn version_middleware(request: Request, next: Next) -> Response {
    let version = request
        .headers()
        .get(API_VERSION_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(API_VERSION);

    // Validate version
    if !is_supported_version(version) {
        return (
            StatusCode::BAD_REQUEST,
            format!("Unsupported API version: {}. Supported: v1", version),
        )
            .into_response();
    }

    let mut response = next.run(request).await;

    // Add version header to response
    response
        .headers_mut()
        .insert(API_VERSION_HEADER, HeaderValue::from_static(API_VERSION));

    response
}

fn is_supported_version(version: &str) -> bool {
    matches!(version, "v1" | "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supported_versions() {
        assert!(is_supported_version("v1"));
        assert!(is_supported_version("1"));
        assert!(!is_supported_version("v2"));
        assert!(!is_supported_version("invalid"));
    }
}
