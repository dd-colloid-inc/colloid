# Configuration Guide

Complete configuration reference for Colloid MCP Gateway.

## Configuration File

Colloid uses YAML configuration files. Default location: `config.yaml`

```bash
# Use default config.yaml
colloid

# Specify config file
colloid --config /path/to/config.yaml

# Environment variable
CONFIG_PATH=/path/to/config.yaml colloid
```

---

## Complete Configuration Example

```yaml
# =============================================================================
# Server Configuration
# =============================================================================
server:
  host: "0.0.0.0"           # Bind address
  port: 3001                 # Listen port
  public_url: "https://mcp.example.com"  # Public URL for client configs

# =============================================================================
# Authentication
# =============================================================================
auth:
  api_keys:
    - key: "mcp_admin_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
      subject: "admin@example.com"
      roles:
        - admin
    
    - key: "mcp_dev_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
      subject: "developer@example.com"
      roles:
        - developer

# =============================================================================
# Role-Based Access Control
# =============================================================================
rbac:
  roles:
    - name: admin
      permissions:
        - resource: "*"
          actions: ["*"]
    
    - name: developer
      permissions:
        - resource: "tool:*"
          actions: ["list", "execute"]
        - resource: "resource:*"
          actions: ["list", "read"]

# =============================================================================
# Rate Limiting
# =============================================================================
rate_limit:
  default:
    requests_per_minute: 60
    burst: 10
  roles:
    admin:
      requests_per_minute: 1000
      burst: 100

# =============================================================================
# MCP Servers
# =============================================================================
servers:
  # Process Runtime (local)
  - id: github
    command: npx
    args:
      - "-y"
      - "@modelcontextprotocol/server-github"
    env:
      GITHUB_TOKEN: "${GITHUB_TOKEN}"

  # Container Runtime (isolated)
  - id: untrusted-server
    runtime:
      type: container
      image: "some-image:latest"
      security:
        network_mode: none
        read_only: true
      resources:
        memory: "256Mi"
        cpu: "0.5"

  # Remote Runtime (external)
  - id: external
    runtime:
      type: remote
      url: "https://mcp.external.com"
      headers:
        Authorization: "Bearer ${EXTERNAL_TOKEN}"

# =============================================================================
# Resilience
# =============================================================================
resilience:
  timeout:
    default: 30s
    initialize: 10s
    tool_call: 60s
  
  retry:
    max_attempts: 3
    initial_delay: 100ms
    max_delay: 5s
    multiplier: 2.0
  
  circuit_breaker:
    failure_threshold: 5
    recovery_timeout: 30s
    success_threshold: 3

# =============================================================================
# Observability
# =============================================================================
telemetry:
  service_name: "colloid"
  
  traces:
    enabled: true
    endpoint: "http://otel-collector:4317"
    sampling_ratio: 0.1
  
  metrics:
    enabled: true
    endpoint: "http://otel-collector:4317"

audit:
  enabled: true
  outputs:
    - type: file
      path: /var/log/colloid/audit.log

# =============================================================================
# Validation
# =============================================================================
validation:
  tool_name:
    pattern: "^[a-zA-Z][a-zA-Z0-9_:-]*$"
    max_length: 256
  json:
    max_depth: 10
    max_size: 1048576
```

---

## Configuration Sections

### Server

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `host` | string | `"0.0.0.0"` | Bind address |
| `port` | integer | `3001` | Listen port |
| `public_url` | string | `null` | Public URL for client configs |

```yaml
server:
  host: "0.0.0.0"
  port: 3001
  public_url: "https://mcp.example.com"
```

### Authentication

| Option | Type | Required | Description |
|--------|------|----------|-------------|
| `api_keys` | array | Yes | List of API key configurations |
| `api_keys[].key` | string | Yes | API key (min 32 chars) |
| `api_keys[].subject` | string | Yes | User identifier |
| `api_keys[].roles` | array | Yes | Assigned roles |

```yaml
auth:
  api_keys:
    - key: "mcp_admin_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
      subject: "admin@example.com"
      roles:
        - admin
```

### RBAC

| Option | Type | Description |
|--------|------|-------------|
| `roles` | array | Role definitions |
| `roles[].name` | string | Role name |
| `roles[].permissions` | array | Permission rules |
| `permissions[].resource` | string | Resource pattern |
| `permissions[].actions` | array | Allowed actions |

```yaml
rbac:
  roles:
    - name: developer
      permissions:
        - resource: "tool:github:*"
          actions: ["list", "execute"]
```

**Resource Patterns:**
- `*` - All resources
- `tool:*` - All tools
- `tool:github:*` - All GitHub tools
- `tool:github:create_issue` - Specific tool

**Actions:**
- `list` - List resources
- `execute` - Execute tools
- `read` - Read resources
- `*` - All actions

### Rate Limiting

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `default.requests_per_minute` | integer | `60` | Default rate limit |
| `default.burst` | integer | `10` | Burst allowance |
| `roles.<role>` | object | - | Per-role overrides |

```yaml
rate_limit:
  default:
    requests_per_minute: 60
    burst: 10
  roles:
    admin:
      requests_per_minute: 1000
      burst: 100
```

### MCP Servers

#### Process Runtime

```yaml
servers:
  - id: github                    # Unique identifier
    command: npx                  # Command to run
    args:                         # Command arguments
      - "-y"
      - "@modelcontextprotocol/server-github"
    env:                          # Environment variables
      GITHUB_TOKEN: "ghp_xxx"
```

#### Container Runtime

```yaml
servers:
  - id: isolated-server
    runtime:
      type: container
      image: "image:tag"          # Docker image
      
      security:
        network_mode: none        # none | bridge | host
        read_only: true           # Read-only filesystem
        cap_drop: ["ALL"]         # Capabilities to drop
        cap_add: []               # Capabilities to add
        seccomp_profile: strict   # Seccomp profile
        user: "1000:1000"         # User:Group
      
      resources:
        memory: "256Mi"           # Memory limit
        cpu: "0.5"                # CPU limit
        pids_limit: 100           # Process limit
    
    env:
      API_KEY: "secret"
```

#### Remote Runtime

```yaml
servers:
  - id: external
    runtime:
      type: remote
      url: "https://mcp.example.com"
      headers:
        Authorization: "Bearer token"
      timeout: 30s
```

### Resilience

#### Timeout

```yaml
resilience:
  timeout:
    default: 30s        # Default timeout
    initialize: 10s     # Server initialization
    tool_call: 60s      # Tool execution
    health_check: 5s    # Health checks
```

#### Retry

```yaml
resilience:
  retry:
    max_attempts: 3           # Maximum retry attempts
    initial_delay: 100ms      # Initial delay
    max_delay: 5s             # Maximum delay
    multiplier: 2.0           # Exponential backoff multiplier
```

#### Circuit Breaker

```yaml
resilience:
  circuit_breaker:
    failure_threshold: 5      # Failures before opening
    recovery_timeout: 30s     # Time before half-open
    success_threshold: 3      # Successes to close
```

### Telemetry

```yaml
telemetry:
  service_name: "colloid"
  environment: "production"
  
  traces:
    enabled: true
    endpoint: "http://otel-collector:4317"
    sampling_ratio: 0.1       # 10% sampling in production
  
  metrics:
    enabled: true
    endpoint: "http://otel-collector:4317"
    export_interval: 15s
```

### Audit

```yaml
audit:
  enabled: true
  
  outputs:
    - type: file
      path: /var/log/colloid/audit.log
      rotation:
        max_size: 100MB
        max_files: 10
    
    - type: stdout
      format: json
  
  events:
    - auth.*
    - tool.*
    - rate.*
```

### Validation

```yaml
validation:
  tool_name:
    pattern: "^[a-zA-Z][a-zA-Z0-9_:-]*$"
    min_length: 3
    max_length: 256
  
  json:
    max_depth: 10
    max_size: 1048576    # 1MB
  
  request:
    max_body_size: 1048576
```

### Secrets Management

Colloid provides AES-256-GCM encryption at rest for sensitive data with multiple storage providers.

```yaml
secrets:
  # Enable secrets management
  enabled: true

  # Encryption key (64 hex characters = 32 bytes for AES-256)
  # Generate with: openssl rand -hex 32
  encryption_key_env: "COLLOID_ENCRYPTION_KEY"  # Read from environment variable
  # Or specify directly (not recommended for production):
  # encryption_key: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"

  # Provider type: "memory", "file", "env", or "vault"
  provider: "memory"

  # File provider settings
  file_path: "secrets.json"

  # HashiCorp Vault provider settings
  vault_addr: "http://127.0.0.1:8200"  # Or use VAULT_ADDR env var
  vault_token: "hvs.xxx"               # Or use VAULT_TOKEN env var
  vault_mount: "secret"
```

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `enabled` | boolean | `false` | Enable secrets management |
| `encryption_key` | string | - | 64 hex char encryption key |
| `encryption_key_env` | string | - | Env var containing encryption key |
| `provider` | string | `"memory"` | Storage provider: memory, file, env, vault |
| `file_path` | string | `"secrets.json"` | Path for file provider |
| `vault_addr` | string | - | Vault server address |
| `vault_token` | string | - | Vault authentication token |
| `vault_mount` | string | `"secret"` | Vault mount path |

**Providers:**
- **memory**: In-memory storage (lost on restart, good for development)
- **file**: JSON file with encrypted values
- **env**: Environment variables (ideal for Kubernetes secrets)
- **vault**: HashiCorp Vault KV v2 secrets engine

#### Secret References in Server Environment

You can reference secrets in server environment variables using the `${secret:path}` syntax:

```yaml
servers:
  - id: github
    command: npx
    args: ["-y", "@modelcontextprotocol/server-github"]
    env:
      # Reference a secret - resolved at server registration
      GITHUB_TOKEN: "${secret:github/token}"
      # Multiple secrets in one value
      CONNECTION_STRING: "host=db user=${secret:db/user} password=${secret:db/password}"
      # Regular env var (no secret reference)
      LOG_LEVEL: "info"
```

For the `env` provider, secrets are read from environment variables with `COLLOID_SECRET_` prefix:
- `${secret:github/token}` → reads `COLLOID_SECRET_GITHUB_TOKEN`
- `${secret:db/password}` → reads `COLLOID_SECRET_DB_PASSWORD`

### Request/Response Filters

```yaml
filters:
  request:
    # Redact sensitive data
    - type: redact
      patterns:
        - "\\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\\.[A-Z|a-z]{2,}\\b"  # Email
        - "\\b\\d{3}-\\d{2}-\\d{4}\\b"  # SSN
        - "ghp_[A-Za-z0-9]{36}"  # GitHub token
    
    # Block dangerous tools
    - type: policy
      rules:
        - action: deny
          tool_pattern: "*:delete_*"
          unless_role: admin
        - action: deny
          tool_pattern: "filesystem:*"
          path_contains: ["/etc", "/root", ".."]
  
  response:
    # Redact secrets from responses
    - type: redact
      patterns:
        - "(?i)(password|secret|token|key)\\s*[:=]\\s*['\"]?[^'\"\\s]+"
```

### Workflows

```yaml
workflows:
  # Load from directory
  directory: "./workflows"
  
  # Global settings
  default_timeout: 300s
  max_parallel_steps: 10
  max_workflow_depth: 5
  
  # Execution limits
  limits:
    max_steps: 50
    max_duration: 600s
    max_retries: 3
  
  # Inline definitions
  definitions:
    - name: simple-workflow
      steps:
        - id: step1
          tool: github:list_repos
```

### Idempotency

```yaml
idempotency:
  enabled: true
  ttl: 86400              # 24 hours
  max_entries: 100000
  
  # Storage backend
  storage:
    type: memory          # memory | redis
    # Redis config
    # redis:
    #   url: "redis://localhost:6379"
    #   prefix: "colloid:idempotency:"
```

---

## Environment Variables

Configuration values can reference environment variables:

```yaml
servers:
  - id: github
    env:
      GITHUB_TOKEN: "${GITHUB_TOKEN}"        # Required
      OPTIONAL_VAR: "${OPTIONAL:-default}"   # With default
```

### Common Environment Variables

| Variable | Description |
|----------|-------------|
| `RUST_LOG` | Log level (`colloid=info,debug`) |
| `CONFIG_PATH` | Config file path |
| `GITHUB_TOKEN` | GitHub API token |
| `SLACK_BOT_TOKEN` | Slack bot token |

---

## Configuration Profiles

### Development

```yaml
server:
  host: "127.0.0.1"
  port: 3001

auth:
  api_keys:
    - key: "dev-key-for-local-development-only!"
      subject: "developer"
      roles: [admin]

rate_limit:
  default:
    requests_per_minute: 1000
    burst: 100

servers:
  - id: github
    command: npx
    args: ["-y", "@modelcontextprotocol/server-github"]
    env:
      GITHUB_TOKEN: "${GITHUB_TOKEN}"
```

### Production

```yaml
server:
  host: "0.0.0.0"
  port: 3001
  public_url: "https://mcp.example.com"

auth:
  api_keys:
    - key: "${ADMIN_API_KEY}"
      subject: "admin@example.com"
      roles: [admin]

rate_limit:
  default:
    requests_per_minute: 60
    burst: 10

resilience:
  circuit_breaker:
    failure_threshold: 5
    recovery_timeout: 30s

telemetry:
  traces:
    enabled: true
    sampling_ratio: 0.1

audit:
  enabled: true
  outputs:
    - type: file
      path: /var/log/colloid/audit.log

servers:
  - id: github
    runtime:
      type: container
      image: "ghcr.io/modelcontextprotocol/server-github:latest"
      security:
        network_mode: bridge
        read_only: true
    env:
      GITHUB_TOKEN: "${GITHUB_TOKEN}"
```

---

## Validation

Validate configuration before starting:

```bash
# Check config syntax
colloid --config config.yaml --validate

# Dry run
colloid --config config.yaml --dry-run
```

---

## See Also

- [Security Guide](SECURITY.md) - Security configuration details
- [Runtimes Guide](RUNTIMES.md) - Runtime configuration
- [Deployment Guide](DEPLOYMENT.md) - Production configuration
