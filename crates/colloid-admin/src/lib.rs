//! Auth, RBAC, and audit for Colloid.

pub mod audit;
pub mod auth;
pub mod error;
pub mod idempotency;
pub mod rbac;
pub mod telemetry;

pub use audit::{AuditEvent, AuditEventType, AuditLogger, AuditOutcome};
pub use auth::{
    ApiKeyValidator, Audience, AuthorizationRequest, Claims, Identity, JwtConfig, JwtValidator,
    OAuth2Config, OAuth2Provider, Pkce, TokenIntrospection, TokenSet,
};
pub use error::{AdminError, Result};
pub use idempotency::{IdempotencyConfig, IdempotencyStore};
pub use rbac::{Permission, RateLimitConfig, RateLimiter, RbacEngine, Role};
pub use telemetry::{
    get_metrics_output, inc_requests_error, inc_requests_success, inc_requests_total,
    inc_tool_calls, init_telemetry, shutdown_telemetry, CircuitBreakerMetrics, HealthCheckMetrics,
    RateLimiterMetrics, RequestMetrics, SpanBuilder, TelemetryConfig,
};
