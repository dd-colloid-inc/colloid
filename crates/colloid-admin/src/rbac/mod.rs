//! RBAC and rate limiting module.

mod engine;
mod rate_limit;

pub use engine::{Permission, RbacEngine, Role};
pub use rate_limit::{RateLimitConfig, RateLimiter};
