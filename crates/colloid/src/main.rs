//! Colloid - MCP Gateway

use std::collections::HashMap;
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
use colloid_core::{InputValidator, InspectionEngine, SessionManager, ToolRouter};
use colloid_server::{
    ContainerConfig, EnvProvider, FileProvider, MemoryProvider, ProcessConfig, RemoteConfig,
    SecretProvider, SecretStore, ServerRegistry, VaultProvider,
};
use regex::Regex;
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

/// Resolve secret references in environment variables.
/// Syntax: ${secret:path} where path is the secret path in the store.
async fn resolve_env_secrets(
    env: &HashMap<String, String>,
    secrets: &Option<SecretStore>,
) -> HashMap<String, String> {
    let re = Regex::new(r"\$\{secret:([^}]+)\}").unwrap();
    let mut resolved = HashMap::new();

    for (key, value) in env {
        if let Some(store) = secrets {
            let mut result = value.clone();
            for cap in re.captures_iter(value) {
                let secret_path = &cap[1];
                match store.get(secret_path).await {
                    Ok(secret_value) => {
                        result = result.replace(&cap[0], &secret_value);
                    }
                    Err(e) => {
                        tracing::warn!(
                            path = %secret_path,
                            error = %e,
                            "Failed to resolve secret reference"
                        );
                    }
                }
            }
            resolved.insert(key.clone(), result);
        } else {
            // No secrets store, keep original value
            resolved.insert(key.clone(), value.clone());
        }
    }

    resolved
}

/// Current API version.
pub const API_VERSION: &str = "v1";

#[derive(Parser)]
#[command(name = "colloid", version, about = "Colloid - MCP Gateway")]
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
    /// MCP Call Inspection engine.
    pub inspection: InspectionEngine,
    /// Encrypted secrets store.
    pub secrets: Option<SecretStore>,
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

    // Initialize secrets store first (needed for resolving ${secret:path} in server env vars)
    let secrets = if config.secrets.enabled {
        if let Some(key) = config.secrets.get_encryption_key() {
            let provider_result: Result<Box<dyn SecretProvider>, _> =
                match config.secrets.provider.as_str() {
                    "env" => {
                        Ok(Box::new(EnvProvider::new("COLLOID_SECRET_"))
                            as Box<dyn SecretProvider>)
                    }
                    "file" => {
                        let path = config
                            .secrets
                            .file_path
                            .clone()
                            .unwrap_or_else(|| "secrets.json".to_string());
                        FileProvider::new(path.into())
                            .map(|p| Box::new(p) as Box<dyn SecretProvider>)
                    }
                    "vault" => {
                        let addr = config
                            .secrets
                            .vault_addr
                            .clone()
                            .or_else(|| std::env::var("VAULT_ADDR").ok())
                            .unwrap_or_else(|| "http://127.0.0.1:8200".to_string());
                        let token = config
                            .secrets
                            .vault_token
                            .clone()
                            .or_else(|| std::env::var("VAULT_TOKEN").ok())
                            .unwrap_or_default();
                        Ok(Box::new(VaultProvider::new(
                            addr,
                            token,
                            config.secrets.vault_mount.clone(),
                        )) as Box<dyn SecretProvider>)
                    }
                    _ => Ok(Box::new(MemoryProvider::new()) as Box<dyn SecretProvider>),
                };

            match provider_result {
                Ok(provider) => match SecretStore::from_hex_key(provider, &key) {
                    Ok(store) => {
                        tracing::info!(provider = %config.secrets.provider, "Secrets store initialized");
                        Some(store)
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "Failed to initialize secrets store");
                        None
                    }
                },
                Err(e) => {
                    tracing::error!(error = %e, "Failed to create secrets provider");
                    None
                }
            }
        } else {
            tracing::warn!("Secrets enabled but no encryption key configured");
            None
        }
    } else {
        None
    };

    // Register MCP servers
    let servers = ServerRegistry::new();

    // Check if any server uses container runtime
    let needs_container_runtime = config
        .servers
        .iter()
        .any(|s| s.runtime.r#type == "container");

    if needs_container_runtime {
        match servers.init_container_runtime().await {
            Ok(_) => tracing::info!("Docker container runtime initialized"),
            Err(e) => tracing::warn!(error = %e, "Failed to initialize container runtime"),
        }
    }

    for server_config in &config.servers {
        let runtime_type = &server_config.runtime.r#type;

        // Resolve secret references in environment variables
        let resolved_env = resolve_env_secrets(&server_config.env, &secrets).await;

        let result = match runtime_type.as_str() {
            "process" => {
                let process_config = ProcessConfig {
                    command: server_config.command.clone(),
                    args: server_config.args.clone(),
                    env: resolved_env,
                };
                servers
                    .register(server_config.id.clone(), process_config)
                    .await
            }
            "container" => {
                let image = server_config
                    .runtime
                    .image
                    .clone()
                    .unwrap_or_else(|| "".to_string());
                if image.is_empty() {
                    tracing::error!(
                        server_id = %server_config.id,
                        "Container runtime requires 'image' to be specified"
                    );
                    continue;
                }
                let container_config = ContainerConfig {
                    image,
                    env: resolved_env,
                    memory_limit: server_config.runtime.memory_limit,
                    cpu_limit: server_config.runtime.cpu_limit,
                    network_mode: server_config.runtime.network_mode.clone(),
                    read_only: server_config.runtime.read_only.unwrap_or(true),
                    seccomp_profile: server_config.runtime.seccomp_profile.clone(),
                    cap_drop: server_config
                        .runtime
                        .cap_drop
                        .clone()
                        .unwrap_or_else(|| vec!["ALL".to_string()]),
                };
                servers
                    .register_container(server_config.id.clone(), container_config)
                    .await
            }
            "remote" => {
                let url = server_config
                    .runtime
                    .url
                    .clone()
                    .unwrap_or_else(|| "".to_string());
                if url.is_empty() {
                    tracing::error!(
                        server_id = %server_config.id,
                        "Remote runtime requires 'url' to be specified"
                    );
                    continue;
                }
                let remote_config = RemoteConfig {
                    url,
                    auth_header: server_config.runtime.auth_header.clone(),
                    timeout_secs: server_config.runtime.timeout_secs.unwrap_or(30),
                    allow_private_networks: server_config
                        .runtime
                        .allow_private_networks
                        .unwrap_or(false),
                };
                servers
                    .register_remote(server_config.id.clone(), remote_config)
                    .await
            }
            _ => {
                tracing::error!(
                    server_id = %server_config.id,
                    runtime = %runtime_type,
                    "Unknown runtime type"
                );
                continue;
            }
        };

        match result {
            Ok(_) => tracing::info!(
                server_id = %server_config.id,
                runtime = %runtime_type,
                "Registered MCP server"
            ),
            Err(e) => {
                tracing::error!(
                    server_id = %server_config.id,
                    runtime = %runtime_type,
                    error = %e,
                    "Failed to register MCP server"
                )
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

    // Initialize inspection engine
    let inspection = InspectionEngine::from_config(&config.inspection);
    if inspection.is_enabled() {
        let policy_count = inspection.policies().len();
        tracing::info!(policies = policy_count, "MCP Call Inspection enabled");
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
        inspection,
        secrets,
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
