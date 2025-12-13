//! Kubernetes controller for MCPServer resources.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use futures::StreamExt;
use kube::{
    api::{Api, Patch, PatchParams},
    runtime::{
        controller::{Action, Controller},
        watcher::Config as WatcherConfig,
    },
    Client, ResourceExt,
};
use tracing::{error, info, warn};

use crate::crd::{MCPServer, MCPServerStatus, RuntimeType, ServerPhase, StatusCondition};
use crate::error::{Error, Result};

/// Context for the controller.
pub struct Context {
    /// Kubernetes client.
    pub client: Client,
    /// Colloid gateway URL for registration.
    pub gateway_url: Option<String>,
}

/// Reconcile a single MCPServer resource.
#[tracing::instrument(skip(ctx, server), fields(name = %server.name_any(), namespace = server.namespace()))]
pub async fn reconcile(server: Arc<MCPServer>, ctx: Arc<Context>) -> Result<Action> {
    let name = server.name_any();
    let namespace = server.namespace().unwrap_or_default();

    info!("Reconciling MCPServer");

    let servers: Api<MCPServer> = Api::namespaced(ctx.client.clone(), &namespace);

    // Check if being deleted
    if server.metadata.deletion_timestamp.is_some() {
        info!("MCPServer is being deleted");
        return handle_deletion(&servers, &server).await;
    }

    // Ensure finalizer is set
    if !has_finalizer(&server) {
        add_finalizer(&servers, &name).await?;
        return Ok(Action::requeue(Duration::from_secs(1)));
    }

    // Skip if disabled
    if !server.spec.enabled {
        info!("MCPServer is disabled, skipping");
        return update_status(
            &servers,
            &name,
            ServerPhase::Pending,
            "Server is disabled",
            None,
        )
        .await;
    }

    // Reconcile based on runtime type
    let result = match server.spec.runtime.runtime_type {
        RuntimeType::Process => reconcile_process(&server, &ctx).await,
        RuntimeType::Container => reconcile_container(&server, &ctx).await,
        RuntimeType::Remote => reconcile_remote(&server, &ctx).await,
    };

    match result {
        Ok(phase) => update_status(&servers, &name, phase, "Reconciled successfully", None).await,
        Err(e) => {
            error!(error = %e, "Reconciliation failed");
            update_status(
                &servers,
                &name,
                ServerPhase::Error,
                "Reconciliation failed",
                Some(e.to_string()),
            )
            .await
        }
    }
}

/// Handle errors during reconciliation.
pub fn error_policy(server: Arc<MCPServer>, error: &Error, _ctx: Arc<Context>) -> Action {
    warn!(
        name = %server.name_any(),
        error = %error,
        "Reconciliation error, will retry"
    );
    Action::requeue(Duration::from_secs(30))
}

/// Reconcile a process-based MCP server.
async fn reconcile_process(server: &MCPServer, _ctx: &Context) -> Result<ServerPhase> {
    let process_config = server
        .spec
        .runtime
        .process
        .as_ref()
        .ok_or_else(|| Error::InvalidConfig("Process runtime config missing".into()))?;

    info!(
        command = %process_config.command,
        "Reconciling process runtime"
    );

    // For process runtime, we would typically:
    // 1. Create a Pod or DaemonSet to run the process
    // 2. Configure environment variables
    // 3. Set up health checks

    // For now, just mark as running (actual implementation would create K8s resources)
    Ok(ServerPhase::Running)
}

/// Reconcile a container-based MCP server.
async fn reconcile_container(server: &MCPServer, _ctx: &Context) -> Result<ServerPhase> {
    let container_config = server
        .spec
        .runtime
        .container
        .as_ref()
        .ok_or_else(|| Error::InvalidConfig("Container runtime config missing".into()))?;

    info!(
        image = %container_config.image,
        "Reconciling container runtime"
    );

    // For container runtime, we would:
    // 1. Create a Deployment with the container image
    // 2. Create a Service for networking
    // 3. Configure security context, volumes, etc.
    // 4. Set up health checks via readiness/liveness probes

    // For now, just mark as running (actual implementation would create K8s resources)
    Ok(ServerPhase::Running)
}

/// Reconcile a remote MCP server.
async fn reconcile_remote(server: &MCPServer, _ctx: &Context) -> Result<ServerPhase> {
    let remote_config = server
        .spec
        .runtime
        .remote
        .as_ref()
        .ok_or_else(|| Error::InvalidConfig("Remote runtime config missing".into()))?;

    info!(
        url = %remote_config.url,
        "Reconciling remote runtime"
    );

    // For remote runtime, we would:
    // 1. Verify the remote endpoint is accessible
    // 2. Register it with the gateway
    // 3. Set up periodic health checks

    // For now, just mark as running (actual implementation would verify connectivity)
    Ok(ServerPhase::Running)
}

/// Handle deletion of an MCPServer.
async fn handle_deletion(api: &Api<MCPServer>, server: &MCPServer) -> Result<Action> {
    let name = server.name_any();

    info!("Handling deletion");

    // Clean up any resources created by this server
    // (Deployments, Services, ConfigMaps, etc.)

    // Remove finalizer to allow deletion to proceed
    remove_finalizer(api, &name).await?;

    Ok(Action::await_change())
}

/// Update the status of an MCPServer.
async fn update_status(
    api: &Api<MCPServer>,
    name: &str,
    phase: ServerPhase,
    message: &str,
    error: Option<String>,
) -> Result<Action> {
    let now = Utc::now().to_rfc3339();

    let status = MCPServerStatus {
        phase: phase.clone(),
        conditions: vec![StatusCondition {
            condition_type: "Ready".to_string(),
            status: if phase == ServerPhase::Running {
                "True"
            } else {
                "False"
            }
            .to_string(),
            reason: format!("{:?}", phase),
            message: message.to_string(),
            last_transition_time: Some(now.clone()),
            observed_generation: None,
        }],
        ready_replicas: if phase == ServerPhase::Running { 1 } else { 0 },
        replicas: 1,
        last_health_check: Some(now),
        observed_generation: None,
        message: error,
        endpoint: None,
    };

    let patch = serde_json::json!({ "status": status });
    api.patch_status(name, &PatchParams::default(), &Patch::Merge(&patch))
        .await
        .map_err(Error::Kube)?;

    // Requeue for periodic reconciliation
    let requeue_after = match phase {
        ServerPhase::Running => Duration::from_secs(60),
        ServerPhase::Error => Duration::from_secs(30),
        _ => Duration::from_secs(5),
    };

    Ok(Action::requeue(requeue_after))
}

const FINALIZER: &str = "colloid.dev/finalizer";

/// Check if the server has our finalizer.
fn has_finalizer(server: &MCPServer) -> bool {
    server
        .metadata
        .finalizers
        .as_ref()
        .map(|f| f.contains(&FINALIZER.to_string()))
        .unwrap_or(false)
}

/// Add finalizer to the server.
async fn add_finalizer(api: &Api<MCPServer>, name: &str) -> Result<()> {
    let patch = serde_json::json!({
        "metadata": {
            "finalizers": [FINALIZER]
        }
    });

    api.patch(name, &PatchParams::default(), &Patch::Merge(&patch))
        .await
        .map_err(Error::Kube)?;

    info!("Added finalizer");
    Ok(())
}

/// Remove finalizer from the server.
async fn remove_finalizer(api: &Api<MCPServer>, name: &str) -> Result<()> {
    let patch = serde_json::json!({
        "metadata": {
            "finalizers": null
        }
    });

    api.patch(name, &PatchParams::default(), &Patch::Merge(&patch))
        .await
        .map_err(Error::Kube)?;

    info!("Removed finalizer");
    Ok(())
}

/// Start the controller.
pub async fn run(client: Client, gateway_url: Option<String>) -> Result<()> {
    let servers = Api::<MCPServer>::all(client.clone());

    let context = Arc::new(Context {
        client,
        gateway_url,
    });

    info!("Starting MCPServer controller");

    Controller::new(servers, WatcherConfig::default())
        .run(reconcile, error_policy, context)
        .for_each(|result| async move {
            match result {
                Ok((obj, _action)) => {
                    info!(name = %obj.name, "Reconciled successfully");
                }
                Err(e) => {
                    error!(error = %e, "Reconciliation failed");
                }
            }
        })
        .await;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crd::{MCPServerSpec, ProcessRuntimeConfig, RuntimeConfig};
    use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;

    fn create_test_server() -> MCPServer {
        MCPServer {
            metadata: ObjectMeta {
                name: Some("test-server".to_string()),
                namespace: Some("default".to_string()),
                ..Default::default()
            },
            spec: MCPServerSpec {
                runtime: RuntimeConfig {
                    runtime_type: RuntimeType::Process,
                    process: Some(ProcessRuntimeConfig {
                        command: "node".to_string(),
                        args: vec!["server.js".to_string()],
                        working_dir: None,
                    }),
                    container: None,
                    remote: None,
                },
                health_check: None,
                resources: None,
                env: Default::default(),
                env_from: vec![],
                labels: Default::default(),
                annotations: Default::default(),
                replicas: 1,
                enabled: true,
            },
            status: None,
        }
    }

    #[test]
    fn test_has_finalizer_empty() {
        let server = create_test_server();
        assert!(!has_finalizer(&server));
    }

    #[test]
    fn test_has_finalizer_present() {
        let mut server = create_test_server();
        server.metadata.finalizers = Some(vec![FINALIZER.to_string()]);
        assert!(has_finalizer(&server));
    }

    #[test]
    fn test_has_finalizer_other() {
        let mut server = create_test_server();
        server.metadata.finalizers = Some(vec!["other.io/finalizer".to_string()]);
        assert!(!has_finalizer(&server));
    }
}
