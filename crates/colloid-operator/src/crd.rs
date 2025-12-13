//! Custom Resource Definitions for MCP servers.

use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// MCPServer Custom Resource Definition.
///
/// Defines an MCP server that the Colloid gateway should manage.
#[derive(CustomResource, Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[kube(
    group = "colloid.dev",
    version = "v1alpha1",
    kind = "MCPServer",
    namespaced,
    status = "MCPServerStatus",
    printcolumn = r#"{"name":"Runtime","type":"string","jsonPath":".spec.runtime.type"}"#,
    printcolumn = r#"{"name":"Ready","type":"string","jsonPath":".status.conditions[?(@.type=='Ready')].status"}"#,
    printcolumn = r#"{"name":"Age","type":"date","jsonPath":".metadata.creationTimestamp"}"#
)]
#[serde(rename_all = "camelCase")]
pub struct MCPServerSpec {
    /// Runtime configuration for the MCP server.
    pub runtime: RuntimeConfig,

    /// Health check configuration.
    #[serde(default)]
    pub health_check: Option<HealthCheckConfig>,

    /// Resource limits for the server.
    #[serde(default)]
    pub resources: Option<ResourceConfig>,

    /// Environment variables for the server.
    #[serde(default)]
    pub env: BTreeMap<String, EnvValue>,

    /// Secret references for sensitive environment variables.
    #[serde(default)]
    pub env_from: Vec<EnvFromSource>,

    /// Labels to apply to managed resources.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,

    /// Annotations to apply to managed resources.
    #[serde(default)]
    pub annotations: BTreeMap<String, String>,

    /// Number of replicas (for remote runtime only).
    #[serde(default = "default_replicas")]
    pub replicas: i32,

    /// Whether the server is enabled.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_replicas() -> i32 {
    1
}

fn default_enabled() -> bool {
    true
}

/// Runtime configuration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeConfig {
    /// Runtime type: process, container, or remote.
    #[serde(rename = "type")]
    pub runtime_type: RuntimeType,

    /// Process runtime configuration.
    #[serde(default)]
    pub process: Option<ProcessRuntimeConfig>,

    /// Container runtime configuration.
    #[serde(default)]
    pub container: Option<ContainerRuntimeConfig>,

    /// Remote runtime configuration.
    #[serde(default)]
    pub remote: Option<RemoteRuntimeConfig>,
}

/// Runtime type enumeration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeType {
    /// Stdio process runtime.
    Process,
    /// Container runtime (Docker/containerd).
    Container,
    /// Remote HTTP runtime.
    Remote,
}

/// Process runtime configuration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRuntimeConfig {
    /// Command to execute.
    pub command: String,

    /// Command arguments.
    #[serde(default)]
    pub args: Vec<String>,

    /// Working directory.
    #[serde(default)]
    pub working_dir: Option<String>,
}

/// Container runtime configuration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ContainerRuntimeConfig {
    /// Container image.
    pub image: String,

    /// Image pull policy.
    #[serde(default = "default_pull_policy")]
    pub image_pull_policy: String,

    /// Command override.
    #[serde(default)]
    pub command: Vec<String>,

    /// Arguments override.
    #[serde(default)]
    pub args: Vec<String>,

    /// Security context.
    #[serde(default)]
    pub security_context: Option<SecurityContext>,

    /// Volume mounts.
    #[serde(default)]
    pub volume_mounts: Vec<VolumeMount>,

    /// Volumes.
    #[serde(default)]
    pub volumes: Vec<Volume>,
}

fn default_pull_policy() -> String {
    "IfNotPresent".to_string()
}

/// Remote runtime configuration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRuntimeConfig {
    /// URL of the remote MCP server.
    pub url: String,

    /// Headers to include in requests.
    #[serde(default)]
    pub headers: BTreeMap<String, String>,

    /// TLS configuration.
    #[serde(default)]
    pub tls: Option<TlsConfig>,

    /// Connection timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u32,
}

fn default_timeout() -> u32 {
    30
}

/// TLS configuration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TlsConfig {
    /// Skip TLS verification (not recommended for production).
    #[serde(default)]
    pub insecure_skip_verify: bool,

    /// CA certificate secret reference.
    #[serde(default)]
    pub ca_secret: Option<SecretKeyRef>,

    /// Client certificate secret reference.
    #[serde(default)]
    pub client_cert_secret: Option<SecretKeyRef>,

    /// Client key secret reference.
    #[serde(default)]
    pub client_key_secret: Option<SecretKeyRef>,
}

/// Health check configuration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckConfig {
    /// Interval between health checks in seconds.
    #[serde(default = "default_interval")]
    pub interval_seconds: u32,

    /// Timeout for health check in seconds.
    #[serde(default = "default_health_timeout")]
    pub timeout_seconds: u32,

    /// Number of consecutive failures before marking unhealthy.
    #[serde(default = "default_failure_threshold")]
    pub failure_threshold: u32,

    /// Number of consecutive successes before marking healthy.
    #[serde(default = "default_success_threshold")]
    pub success_threshold: u32,
}

fn default_interval() -> u32 {
    30
}

fn default_health_timeout() -> u32 {
    5
}

fn default_failure_threshold() -> u32 {
    3
}

fn default_success_threshold() -> u32 {
    1
}

/// Resource configuration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResourceConfig {
    /// Resource limits.
    #[serde(default)]
    pub limits: Option<ResourceRequirements>,

    /// Resource requests.
    #[serde(default)]
    pub requests: Option<ResourceRequirements>,
}

/// Resource requirements.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResourceRequirements {
    /// CPU limit/request (e.g., "100m", "1").
    #[serde(default)]
    pub cpu: Option<String>,

    /// Memory limit/request (e.g., "128Mi", "1Gi").
    #[serde(default)]
    pub memory: Option<String>,
}

/// Environment variable value.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvValue {
    /// Direct value.
    #[serde(default)]
    pub value: Option<String>,

    /// Value from secret.
    #[serde(default)]
    pub value_from: Option<EnvValueFrom>,
}

/// Environment variable value source.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvValueFrom {
    /// Secret key reference.
    #[serde(default)]
    pub secret_key_ref: Option<SecretKeyRef>,

    /// ConfigMap key reference.
    #[serde(default)]
    pub config_map_key_ref: Option<ConfigMapKeyRef>,
}

/// Secret key reference.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SecretKeyRef {
    /// Name of the secret.
    pub name: String,

    /// Key within the secret.
    pub key: String,

    /// Whether the secret is optional.
    #[serde(default)]
    pub optional: bool,
}

/// ConfigMap key reference.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfigMapKeyRef {
    /// Name of the ConfigMap.
    pub name: String,

    /// Key within the ConfigMap.
    pub key: String,

    /// Whether the ConfigMap is optional.
    #[serde(default)]
    pub optional: bool,
}

/// Environment from source.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvFromSource {
    /// Prefix for environment variables.
    #[serde(default)]
    pub prefix: Option<String>,

    /// Secret reference.
    #[serde(default)]
    pub secret_ref: Option<LocalObjectReference>,

    /// ConfigMap reference.
    #[serde(default)]
    pub config_map_ref: Option<LocalObjectReference>,
}

/// Local object reference.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocalObjectReference {
    /// Name of the referenced object.
    pub name: String,
}

/// Security context.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SecurityContext {
    /// Run as non-root user.
    #[serde(default)]
    pub run_as_non_root: Option<bool>,

    /// Run as user ID.
    #[serde(default)]
    pub run_as_user: Option<i64>,

    /// Run as group ID.
    #[serde(default)]
    pub run_as_group: Option<i64>,

    /// Read-only root filesystem.
    #[serde(default)]
    pub read_only_root_filesystem: Option<bool>,

    /// Capabilities to add/drop.
    #[serde(default)]
    pub capabilities: Option<Capabilities>,
}

/// Container capabilities.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    /// Capabilities to add.
    #[serde(default)]
    pub add: Vec<String>,

    /// Capabilities to drop.
    #[serde(default)]
    pub drop: Vec<String>,
}

/// Volume mount.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VolumeMount {
    /// Name of the volume.
    pub name: String,

    /// Mount path in the container.
    pub mount_path: String,

    /// Whether the mount is read-only.
    #[serde(default)]
    pub read_only: bool,

    /// Sub-path within the volume.
    #[serde(default)]
    pub sub_path: Option<String>,
}

/// Volume definition.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    /// Volume name.
    pub name: String,

    /// Secret volume source.
    #[serde(default)]
    pub secret: Option<SecretVolumeSource>,

    /// ConfigMap volume source.
    #[serde(default)]
    pub config_map: Option<ConfigMapVolumeSource>,

    /// EmptyDir volume source.
    #[serde(default)]
    pub empty_dir: Option<EmptyDirVolumeSource>,

    /// PVC volume source.
    #[serde(default)]
    pub persistent_volume_claim: Option<PvcVolumeSource>,
}

/// Secret volume source.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SecretVolumeSource {
    /// Secret name.
    pub secret_name: String,

    /// Items to project.
    #[serde(default)]
    pub items: Vec<KeyToPath>,

    /// Default mode.
    #[serde(default)]
    pub default_mode: Option<i32>,
}

/// ConfigMap volume source.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfigMapVolumeSource {
    /// ConfigMap name.
    pub name: String,

    /// Items to project.
    #[serde(default)]
    pub items: Vec<KeyToPath>,

    /// Default mode.
    #[serde(default)]
    pub default_mode: Option<i32>,
}

/// Key to path mapping.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KeyToPath {
    /// Key in the source.
    pub key: String,

    /// Path to project to.
    pub path: String,

    /// File mode.
    #[serde(default)]
    pub mode: Option<i32>,
}

/// EmptyDir volume source.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EmptyDirVolumeSource {
    /// Medium (empty for default, "Memory" for tmpfs).
    #[serde(default)]
    pub medium: Option<String>,

    /// Size limit.
    #[serde(default)]
    pub size_limit: Option<String>,
}

/// PVC volume source.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PvcVolumeSource {
    /// Claim name.
    pub claim_name: String,

    /// Read-only.
    #[serde(default)]
    pub read_only: bool,
}

/// Status condition for Kubernetes resources.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatusCondition {
    /// Type of condition (e.g., "Ready", "Degraded").
    #[serde(rename = "type")]
    pub condition_type: String,

    /// Status of the condition (True, False, Unknown).
    pub status: String,

    /// Reason for the condition.
    #[serde(default)]
    pub reason: String,

    /// Human-readable message.
    #[serde(default)]
    pub message: String,

    /// Last time the condition transitioned.
    #[serde(default)]
    pub last_transition_time: Option<String>,

    /// Observed generation.
    #[serde(default)]
    pub observed_generation: Option<i64>,
}

/// MCPServer status.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MCPServerStatus {
    /// Current phase of the server.
    #[serde(default)]
    pub phase: ServerPhase,

    /// Conditions for the server.
    #[serde(default)]
    pub conditions: Vec<StatusCondition>,

    /// Number of ready replicas.
    #[serde(default)]
    pub ready_replicas: i32,

    /// Total replicas.
    #[serde(default)]
    pub replicas: i32,

    /// Last time the server was checked.
    #[serde(default)]
    pub last_health_check: Option<String>,

    /// Observed generation.
    #[serde(default)]
    pub observed_generation: Option<i64>,

    /// Error message if in error state.
    #[serde(default)]
    pub message: Option<String>,

    /// Endpoint URL for remote servers.
    #[serde(default)]
    pub endpoint: Option<String>,
}

/// Server phase.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
pub enum ServerPhase {
    /// Server is pending creation.
    #[default]
    Pending,
    /// Server is starting.
    Starting,
    /// Server is running and healthy.
    Running,
    /// Server is degraded but operational.
    Degraded,
    /// Server is in error state.
    Error,
    /// Server is being terminated.
    Terminating,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcpserver_crd_schema() {
        // Verify the CRD can be serialized/deserialized
        let spec = MCPServerSpec {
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
            health_check: Some(HealthCheckConfig {
                interval_seconds: 30,
                timeout_seconds: 5,
                failure_threshold: 3,
                success_threshold: 1,
            }),
            resources: None,
            env: BTreeMap::new(),
            env_from: vec![],
            labels: BTreeMap::new(),
            annotations: BTreeMap::new(),
            replicas: 1,
            enabled: true,
        };

        let json = serde_json::to_string(&spec).unwrap();
        let _: MCPServerSpec = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_container_runtime_config() {
        let config = ContainerRuntimeConfig {
            image: "mcp-server:latest".to_string(),
            image_pull_policy: "Always".to_string(),
            command: vec![],
            args: vec![],
            security_context: Some(SecurityContext {
                run_as_non_root: Some(true),
                run_as_user: Some(1000),
                run_as_group: Some(1000),
                read_only_root_filesystem: Some(true),
                capabilities: Some(Capabilities {
                    add: vec![],
                    drop: vec!["ALL".to_string()],
                }),
            }),
            volume_mounts: vec![],
            volumes: vec![],
        };

        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("runAsNonRoot"));
    }

    #[test]
    fn test_remote_runtime_config() {
        let config = RemoteRuntimeConfig {
            url: "https://mcp.example.com".to_string(),
            headers: BTreeMap::from([("Authorization".to_string(), "Bearer token".to_string())]),
            tls: Some(TlsConfig {
                insecure_skip_verify: false,
                ca_secret: Some(SecretKeyRef {
                    name: "ca-cert".to_string(),
                    key: "ca.crt".to_string(),
                    optional: false,
                }),
                client_cert_secret: None,
                client_key_secret: None,
            }),
            timeout_seconds: 60,
        };

        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("mcp.example.com"));
    }

    #[test]
    fn test_server_status() {
        let status = MCPServerStatus {
            phase: ServerPhase::Running,
            conditions: vec![],
            ready_replicas: 1,
            replicas: 1,
            last_health_check: Some("2024-01-01T00:00:00Z".to_string()),
            observed_generation: Some(1),
            message: None,
            endpoint: Some("http://localhost:8080".to_string()),
        };

        assert_eq!(status.phase, ServerPhase::Running);
        assert_eq!(status.ready_replicas, 1);
    }
}
