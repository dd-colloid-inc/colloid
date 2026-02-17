//! Server registry and runtime for Colloid.

pub mod error;
pub mod pool;
pub mod registry;
pub mod resilience;
pub mod runtime;
pub mod secrets;

pub use error::{Result, ServerError};
pub use pool::{ConnectionPool, PoolConfig, PoolGuard};
pub use registry::{RuntimeType, ServerHandle, ServerInstance, ServerRegistry};
pub use resilience::{
    with_retry, with_timeout, CircuitBreaker, CircuitBreakerConfig, CircuitState, HealthCheck,
    HealthChecker, HealthCheckerConfig, HealthStatus, RetryConfig, TimeoutConfig,
};
pub use runtime::{
    ContainerConfig, ContainerRuntime, ContainerTransport, ProcessConfig, ProcessRuntime,
    RemoteConfig, RemoteRuntime,
};
pub use secrets::{
    validate_secret_path, EnvProvider, FileProvider, MemoryProvider, SecretProvider, SecretStore,
    VaultProvider, KEY_SIZE,
};
