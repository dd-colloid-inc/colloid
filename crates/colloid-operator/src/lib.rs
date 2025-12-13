//! Colloid Kubernetes Operator.
//!
//! This crate provides a Kubernetes operator for managing MCP servers
//! using Custom Resource Definitions (CRDs).
//!
//! ## Features
//!
//! - **MCPServer CRD**: Define MCP servers declaratively in Kubernetes
//! - **Reconciliation**: Automatic management of server lifecycle
//! - **Health Monitoring**: Integrated health checks with status updates
//! - **Multiple Runtimes**: Support for process, container, and remote runtimes
//!
//! ## Example MCPServer Resource
//!
//! ```yaml
//! apiVersion: colloid.dev/v1alpha1
//! kind: MCPServer
//! metadata:
//!   name: github-mcp
//!   namespace: default
//! spec:
//!   runtime:
//!     type: container
//!     container:
//!       image: ghcr.io/modelcontextprotocol/server-github:latest
//!       securityContext:
//!         runAsNonRoot: true
//!         readOnlyRootFilesystem: true
//!   healthCheck:
//!     intervalSeconds: 30
//!     timeoutSeconds: 5
//!   env:
//!     GITHUB_TOKEN:
//!       valueFrom:
//!         secretKeyRef:
//!           name: github-credentials
//!           key: token
//! ```

pub mod controller;
pub mod crd;
pub mod error;

pub use controller::{run, Context};
pub use crd::{MCPServer, MCPServerSpec, MCPServerStatus, RuntimeType, ServerPhase};
pub use error::{Error, Result};

/// Generate CRD YAML for installation.
pub fn generate_crd_yaml() -> String {
    use kube::CustomResourceExt;

    let crd = MCPServer::crd();
    serde_yaml::to_string(&crd).expect("Failed to serialize CRD")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_crd_yaml() {
        let yaml = generate_crd_yaml();
        assert!(yaml.contains("MCPServer"));
        assert!(yaml.contains("colloid.dev"));
        assert!(yaml.contains("v1alpha1"));
    }
}
