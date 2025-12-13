# Add Middleware Command

Create a new middleware component for Colloid.

## Instructions

Create a new middleware named: $ARGUMENTS

Follow these steps:

1. Create the middleware file at `crates/colloid/src/middleware/{name}.rs`

2. Implement the middleware using Axum tower patterns:
```rust
use axum::{
    body::Body,
    extract::State,
    http::{Request, Response},
    middleware::Next,
};
use std::sync::Arc;
use mcp_gateway_core::error::Result;

pub struct {Name}Config {
    // Configuration fields
}

pub async fn {name}_middleware(
    State(config): State<Arc<{Name}Config>>,
    request: Request<Body>,
    next: Next,
) -> Result<Response<Body>> {
    // Pre-processing logic

    let response = next.run(request).await;

    // Post-processing logic

    Ok(response)
}
```

3. For stateful middleware, use the layer pattern:
```rust
use tower::Layer;

#[derive(Clone)]
pub struct {Name}Layer {
    config: Arc<{Name}Config>,
}

impl {Name}Layer {
    pub fn new(config: {Name}Config) -> Self {
        Self {
            config: Arc::new(config),
        }
    }
}

impl<S> Layer<S> for {Name}Layer {
    type Service = {Name}Service<S>;

    fn layer(&self, inner: S) -> Self::Service {
        {Name}Service {
            inner,
            config: self.config.clone(),
        }
    }
}
```

4. Add module to `crates/colloid/src/middleware/mod.rs`:
```rust
mod {name};
pub use {name}::*;
```

5. Wire up in `crates/colloid/src/main.rs` or router:
```rust
let app = Router::new()
    .route("/mcp", post(mcp_handler))
    .layer(middleware::from_fn_with_state(
        config.clone(),
        {name}_middleware,
    ));
```

6. Create tests:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_{name}_middleware() {
        // Test implementation
    }
}
```

7. Update CLAUDE.md if this middleware introduces new patterns

## Common Middleware Types

- **Auth middleware**: Place in `colloid-admin/src/auth/middleware.rs`
- **Rate limiting**: Place in `colloid-admin/src/rate_limit.rs`
- **Request logging**: Place in `colloid/src/middleware/`
- **Metrics**: Place in `colloid-admin/src/metrics/`

Report the files created and any additional steps needed.
