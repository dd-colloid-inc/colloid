//! Colloid - Enterprise MCP Gateway

use std::sync::Arc;

use axum::{
    middleware as axum_mw,
    routing::{get, post},
    Router,
};
use clap::Parser;
use colloid_admin::{
    ApiKeyValidator, AuditLogger, IdempotencyStore, Permission,
    RateLimitConfig as AdminRateLimitConfig, RateLimiter, RbacEngine, Role,
};
use colloid_core::{InputValidator, SessionManager, ToolRouter};
use colloid_server::{ProcessConfig, ServerRegistry};
use tokio::net::TcpListener;
use tokio::signal;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

mod config;
mod handlers;
mod middleware;

use config::Config;
use handlers::WorkflowRegistry;

/// Current API version.
pub const API_VERSION: &str = "v1";

#[derive(Parser)]
#[command(name = "colloid", version, about = "Colloid - Enterprise MCP Gateway")]
struct Cli {
    #[arg(short, long, default_value = "config.yaml")]
    config: String,
}

pub struct AppState {
    pub sessions: SessionManager,
    pub api_keys: ApiKeyValidator,
    pub servers: ServerRegistry,
    pub tool_router: ToolRouter,
    pub validator: InputValidator,
    pub rbac: RbacEngine,
    pub rate_limiter: RateLimiter,
    pub idempotency: IdempotencyStore,
    pub audit: AuditLogger,
    pub workflows: WorkflowRegistry,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env()
                .add_directive("colloid=info".parse()?)
                .add_directive("audit=info".parse()?),
        )
        .init();

    let cli = Cli::parse();

    let config = if std::path::Path::new(&cli.config).exists() {
        tracing::info!(path = %cli.config, "Loading configuration");
        Config::load(&cli.config)?
    } else {
        tracing::info!("Using default configuration");
        Config::default()
    };

    let mut api_keys = ApiKeyValidator::new();
    for key_config in &config.auth.api_keys {
        api_keys.add_key(
            key_config.key.clone(),
            key_config.subject.clone(),
            key_config.roles.clone(),
        );
    }

    // Development-only fallback key (only in debug builds)
    #[cfg(debug_assertions)]
    if config.auth.api_keys.is_empty() {
        tracing::warn!("No API keys configured - using development key. DO NOT USE IN PRODUCTION!");
        api_keys.add_key(
            "dev-key-not-for-production".to_string(),
            "developer@localhost".to_string(),
            vec!["admin".to_string()],
        );
    }

    // In release builds, require explicit API key configuration
    #[cfg(not(debug_assertions))]
    if config.auth.api_keys.is_empty() {
        tracing::error!("No API keys configured. Authentication is required in production.");
        anyhow::bail!("No API keys configured. Please configure at least one API key.");
    }

    let mut rbac = RbacEngine::new();
    rbac.add_role(Role {
        name: "admin".to_string(),
        permissions: vec![Permission {
            resource: "*".to_string(),
            actions: vec!["*".to_string()],
        }],
    });

    let rate_limiter = RateLimiter::new(AdminRateLimitConfig {
        requests_per_minute: config.rate_limit.requests_per_minute,
        burst: config.rate_limit.burst,
    });

    let servers = ServerRegistry::new();
    for server_config in &config.servers {
        let process_config = ProcessConfig {
            command: server_config.command.clone(),
            args: server_config.args.clone(),
            env: server_config.env.clone(),
        };
        match servers
            .register(server_config.id.clone(), process_config)
            .await
        {
            Ok(_) => tracing::info!(server_id = %server_config.id, "Registered MCP server"),
            Err(e) => {
                tracing::error!(server_id = %server_config.id, error = %e, "Failed to register")
            }
        }
    }

    let workflows = WorkflowRegistry::new();

    // Load workflows from config
    for workflow_def in &config.workflows.definitions {
        use colloid_core::{Workflow, WorkflowStep};
        let steps: Vec<WorkflowStep> = workflow_def
            .steps
            .iter()
            .map(|s| WorkflowStep {
                id: s.id.clone(),
                tool: s.tool.clone(),
                inputs: s.inputs.clone(),
                depends_on: s.depends_on.clone(),
                condition: s.condition.clone(),
            })
            .collect();

        let workflow = Workflow {
            name: workflow_def.name.clone(),
            description: workflow_def.description.clone(),
            steps,
            outputs: std::collections::HashMap::new(),
        };
        workflows.register(workflow);
        tracing::info!(workflow = %workflow_def.name, "Registered workflow from config");
    }

    // Load workflows from directory if specified
    if let Some(ref dir) = config.workflows.directory {
        tracing::info!(directory = %dir, "Workflow directory configured (loading not yet implemented)");
    }

    let state = Arc::new(AppState {
        sessions: SessionManager::new(),
        api_keys,
        servers,
        tool_router: ToolRouter::new(),
        validator: InputValidator::default(),
        rbac,
        rate_limiter,
        idempotency: IdempotencyStore::default(),
        audit: AuditLogger::new(),
        workflows,
    });

    // Public routes
    let public = Router::new()
        .route("/health", get(handlers::health_handler))
        .route("/metrics", get(handlers::metrics_handler))
        .route("/servers", get(handlers::list_servers))
        .route("/config", get(handlers::list_clients))
        .route("/config/{client}", get(handlers::client_config))
        .route("/ui", get(handlers::ui_handler));

    // Protected MCP routes (with auth middleware)
    let mcp_routes = Router::new()
        .route("/mcp", post(handlers::mcp_handler))
        .route("/mcp/sse", get(handlers::sse_handler))
        .layer(axum_mw::from_fn_with_state(
            state.clone(),
            middleware::auth_middleware,
        ));

    // Versioned API routes
    let v1_routes = Router::new()
        .route("/mcp", post(handlers::mcp_handler))
        .route("/mcp/sse", get(handlers::sse_handler))
        .layer(axum_mw::from_fn_with_state(
            state.clone(),
            middleware::auth_middleware,
        ));

    // Maximum request body size (1MB for JSON-RPC requests)
    const MAX_BODY_SIZE: usize = 1024 * 1024;

    let app = Router::new()
        .merge(public)
        .merge(mcp_routes)
        .nest("/v1", v1_routes)
        .layer(axum_mw::from_fn(middleware::security_headers_middleware))
        .layer(axum_mw::from_fn(middleware::version_middleware))
        .layer(RequestBodyLimitLayer::new(MAX_BODY_SIZE))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr = format!("{}:{}", config.server.host, config.server.port);
    tracing::info!(
        "Colloid v{} listening on {} (API {})",
        env!("CARGO_PKG_VERSION"),
        addr,
        API_VERSION
    );

    let listener = TcpListener::bind(&addr).await?;

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("Shutdown complete");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("Failed to listen for ctrl+c");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to listen for SIGTERM")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => tracing::info!("Received SIGINT"),
        _ = terminate => tracing::info!("Received SIGTERM"),
    }
}
