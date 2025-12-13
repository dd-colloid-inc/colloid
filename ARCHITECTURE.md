# Colloid Architecture

> *Evenly distributed MCP gateway*

Technical design document for Colloid.

> For developer guide and code patterns, see [CLAUDE.md](CLAUDE.md).
> For usage and API, see [README.md](README.md).
> For documentation index, see [INDEX.md](INDEX.md).

## Design Philosophy

1. **MCP-First**: Every design decision optimized for MCP protocol requirements
2. **Pragmatic Enterprise**: Include what enterprises need, defer the rest
3. **Stateless Gateway**: Horizontal scaling without coordination
4. **Progressive Complexity**: Start simple, add complexity only when needed
5. **Even Distribution**: Like a colloid, requests are evenly distributed across servers

### Inspiration

- [Obot](https://github.com/obot-platform/obot) - MCP management patterns
- [ToolHive](https://github.com/stacklok/toolhive) - Security model
- [KrakenD](https://github.com/krakend/krakend-ce) - Stateless gateway design

---

## System Architecture

```
┌──────────────────────────────────────────────────────────────────────────┐
│                              Colloid                                       │
│                                                                           │
│  ┌─────────────────────────────────────────────────────────────────────┐ │
│  │                    LAYER 1: Ingress                                  │ │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐    │ │
│  │  │ HTTP/SSE   │  │    TLS     │  │   Auth     │  │   CORS     │    │ │
│  │  │ Server     │  │ Termination│  │ OAuth 2.1  │  │            │    │ │
│  │  └────────────┘  └────────────┘  └────────────┘  └────────────┘    │ │
│  └─────────────────────────────────────────────────────────────────────┘ │
│                                    │                                      │
│  ┌─────────────────────────────────────────────────────────────────────┐ │
│  │                    LAYER 2: Request Processing                       │ │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐    │ │
│  │  │  Request   │  │  Workflow  │  │  Session   │  │ Capability │    │ │
│  │  │  Filter    │  │  Engine    │  │  Manager   │  │ Aggregator │    │ │
│  │  └────────────┘  └────────────┘  └────────────┘  └────────────┘    │ │
│  └─────────────────────────────────────────────────────────────────────┘ │
│                                    │                                      │
│  ┌─────────────────────────────────────────────────────────────────────┐ │
│  │                    LAYER 3: MCP Protocol                             │ │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐    │ │
│  │  │   Tool     │  │  Resource  │  │  Prompt    │  │   Secret   │    │ │
│  │  │  Router    │  │  Router    │  │  Router    │  │  Injector  │    │ │
│  │  └────────────┘  └────────────┘  └────────────┘  └────────────┘    │ │
│  └─────────────────────────────────────────────────────────────────────┘ │
│                                    │                                      │
│  ┌─────────────────────────────────────────────────────────────────────┐ │
│  │                    LAYER 4: Governance                               │ │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐    │ │
│  │  │   RBAC     │  │   Rate     │  │   Audit    │  │OpenTelemetry│   │ │
│  │  │   Engine   │  │  Limiter   │  │   Logger   │  │  Tracing   │    │ │
│  │  └────────────┘  └────────────┘  └────────────┘  └────────────┘    │ │
│  └─────────────────────────────────────────────────────────────────────┘ │
│                                    │                                      │
│  ┌─────────────────────────────────────────────────────────────────────┐ │
│  │                    LAYER 5: Server Management                        │ │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐    │ │
│  │  │  Registry  │  │  Health    │  │ Connection │  │ Resilience │    │ │
│  │  │            │  │  Checker   │  │   Pool     │  │            │    │ │
│  │  └────────────┘  └────────────┘  └────────────┘  └────────────┘    │ │
│  └─────────────────────────────────────────────────────────────────────┘ │
│                                    │                                      │
│             ┌──────────────────────┼──────────────────────┐              │
│             ▼                      ▼                      ▼              │
│      ┌─────────────┐        ┌─────────────┐        ┌─────────────┐      │
│      │   Process   │        │  Container  │        │   Remote    │      │
│      │   Runtime   │        │   Runtime   │        │   Proxy     │      │
│      └─────────────┘        └─────────────┘        └─────────────┘      │
└──────────────────────────────────────────────────────────────────────────┘
```

---

## Crate Structure

```
colloid/
├── crates/
│   ├── colloid/                  # Main binary (HTTP server, handlers)
│   ├── colloid-core/             # Protocol, transport, session, router
│   ├── colloid-server/           # Registry, runtime, health, resilience
│   └── colloid-admin/            # Auth, RBAC, audit, metrics, idempotency
```

| Crate | Responsibility |
|-------|----------------|
| `colloid` | HTTP server, request handlers, middleware wiring, client config generator |
| `colloid-core` | MCP protocol types, transport abstractions, session management, routing, request filtering, workflow engine |
| `colloid-server` | Server registry, process/container/remote runtime, health checks, circuit breaker, secret management |
| `colloid-admin` | Authentication (OAuth 2.1), RBAC, audit logging, rate limiting, OpenTelemetry |

---

## MCP-Specific Design

### Why MCP Needs a Gateway

| MCP Characteristic | Gateway Requirement |
|-------------------|---------------------|
| Stateful sessions | Session management per client |
| Capability negotiation | Aggregate capabilities from all servers |
| Tool namespacing | Prevent tool name collisions |
| Resource URI routing | Route by URI scheme to correct server |
| Bidirectional communication | Handle server-initiated requests |

### Session Lifecycle

```
┌────────────────────────────────────────────────────────────────┐
│                    Session Lifecycle                            │
│                                                                 │
│  Client                    Gateway                    Server    │
│    │                          │                          │      │
│    │──── initialize ─────────▶│                          │      │
│    │                          │──── initialize ─────────▶│ (x N)│
│    │                          │◀─── capabilities ────────│      │
│    │◀─── aggregated caps ─────│                          │      │
│    │                          │                          │      │
│    │──── tools/list ─────────▶│                          │      │
│    │                          │──── tools/list ─────────▶│ (x N)│
│    │◀─── namespaced tools ────│◀─── tools ──────────────│      │
│    │                          │                          │      │
│    │──── tools/call ─────────▶│                          │      │
│    │     "github:create_pr"   │──── tools/call ─────────▶│      │
│    │                          │     "create_pr"          │      │
│    │◀─── result ──────────────│◀─── result ─────────────│      │
│                                                                 │
└────────────────────────────────────────────────────────────────┘
```

### Tool Aggregation & Namespacing

Multiple servers may have tools with similar names. Gateway namespaces them:

```
Server "github" tool "create_issue" → Gateway exposes "github:create_issue"
Server "gitlab" tool "create_issue" → Gateway exposes "gitlab:create_issue"
```

### Resource URI Routing

Route resource requests based on URI scheme:

```
github://repo/issues  → github server
postgres://db/table   → database server
file:///workspace/    → filesystem server
```

---

## Request Flow

```
┌────────────────────────────────────────────────────────────────────────┐
│  1. Client Request                                                      │
│     POST /mcp { "method": "tools/call", "params": {"name": "github:..."}}│
│                           │                                             │
│  2. TLS Termination       ▼                                             │
│     ┌─────────────────────────────────────────┐                        │
│     │ Decrypt TLS, verify certificate         │                        │
│     └─────────────────────────────────────────┘                        │
│                           │                                             │
│  3. Authentication        ▼                                             │
│     ┌─────────────────────────────────────────┐                        │
│     │ Validate JWT/API Key → Identity         │                        │
│     └─────────────────────────────────────────┘                        │
│                           │                                             │
│  4. Rate Limiting         ▼                                             │
│     ┌─────────────────────────────────────────┐                        │
│     │ Check rate limit for user/IP            │                        │
│     └─────────────────────────────────────────┘                        │
│                           │                                             │
│  5. Input Validation      ▼                                             │
│     ┌─────────────────────────────────────────┐                        │
│     │ Validate schema, size, depth limits     │                        │
│     └─────────────────────────────────────────┘                        │
│                           │                                             │
│  6. Idempotency Check     ▼                                             │
│     ┌─────────────────────────────────────────┐                        │
│     │ Return cached response if exists        │                        │
│     └─────────────────────────────────────────┘                        │
│                           │                                             │
│  7. Authorization         ▼                                             │
│     ┌─────────────────────────────────────────┐                        │
│     │ RBAC check: can user execute tool?      │                        │
│     └─────────────────────────────────────────┘                        │
│                           │                                             │
│  8. Route & Execute       ▼                                             │
│     ┌─────────────────────────────────────────┐                        │
│     │ Parse "github:create_pr" → github server│                        │
│     │ Apply timeout, circuit breaker, retry   │                        │
│     └─────────────────────────────────────────┘                        │
│                           │                                             │
│  9. Audit Log             ▼                                             │
│     ┌─────────────────────────────────────────┐                        │
│     │ Log: who, what, when, result            │                        │
│     └─────────────────────────────────────────┘                        │
│                           │                                             │
│  10. Response             ▼                                             │
│      Cache if idempotent, return to client                             │
└────────────────────────────────────────────────────────────────────────┘
```

---

## Security Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                 Layer 1: Network                            │
│  • TLS 1.3 required                                        │
│  • Certificate validation                                  │
├─────────────────────────────────────────────────────────────┤
│                 Layer 2: Authentication                     │
│  • OIDC/OAuth 2.0 (primary)                               │
│  • API Keys (secondary)                                    │
│  • JWT validation                                          │
├─────────────────────────────────────────────────────────────┤
│                 Layer 3: Authorization                      │
│  • Role-Based Access Control (RBAC)                        │
│  • Resource-level permissions                              │
│  • Tool execution permissions                              │
├─────────────────────────────────────────────────────────────┤
│                 Layer 4: Rate Limiting                      │
│  • Per-user limits                                         │
│  • Per-IP limits                                           │
│  • Burst protection                                        │
├─────────────────────────────────────────────────────────────┤
│                 Layer 5: Input Validation                   │
│  • JSON schema validation                                  │
│  • Size and depth limits                                   │
│  • Path traversal protection                               │
├─────────────────────────────────────────────────────────────┤
│                 Layer 6: Audit                              │
│  • All actions logged                                      │
│  • Immutable audit trail                                   │
│  • Compliance ready                                        │
└─────────────────────────────────────────────────────────────┘
```

### Threat Model

| Threat | Mitigation |
|--------|------------|
| Unauthorized access | OAuth 2.1 + RBAC |
| Token theft | Short expiry, rotation, PKCE |
| Rate abuse | Per-user rate limiting |
| Data exfiltration | Audit logging, permissions |
| Man-in-the-middle | TLS 1.3 required |
| Injection | Input validation, request filtering |
| Cascading failure | Circuit breaker |
| Container escape | gVisor/seccomp isolation |
| Secret leakage | Encrypted secret store |

---

## Container Isolation

MCP servers can run in isolated containers for enhanced security:

```
┌─────────────────────────────────────────────────────────────────┐
│                    Container Runtime                              │
│                                                                   │
│  ┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐  │
│  │   MCP Server    │  │   MCP Server    │  │   MCP Server    │  │
│  │   (github)      │  │   (database)    │  │   (filesystem)  │  │
│  │                 │  │                 │  │                 │  │
│  │ ┌─────────────┐ │  │ ┌─────────────┐ │  │ ┌─────────────┐ │  │
│  │ │  Seccomp    │ │  │ │  Seccomp    │ │  │ │  Seccomp    │ │  │
│  │ │  Profile    │ │  │ │  Profile    │ │  │ │  Profile    │ │  │
│  │ └─────────────┘ │  │ └─────────────┘ │  │ └─────────────┘ │  │
│  │ ┌─────────────┐ │  │ ┌─────────────┐ │  │ ┌─────────────┐ │  │
│  │ │  Network    │ │  │ │  Network    │ │  │ │  Volume     │ │  │
│  │ │  Isolated   │ │  │ │  DB Only    │ │  │ │  Mounted    │ │  │
│  │ └─────────────┘ │  │ └─────────────┘ │  │ └─────────────┘ │  │
│  └─────────────────┘  └─────────────────┘  └─────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

### Container Security Policies

| Policy | Description |
|--------|-------------|
| Network isolation | No network by default, whitelist allowed hosts |
| Read-only filesystem | Prevent modifications except explicit mounts |
| Resource limits | CPU, memory, disk quotas per container |
| Seccomp profiles | Restrict system calls (no raw sockets, etc.) |
| No privileged mode | Containers run unprivileged |
| User namespace | Run as non-root inside container |

### Runtime Configuration

```yaml
servers:
  - id: github
    runtime:
      type: container
      image: "ghcr.io/modelcontextprotocol/server-github:latest"
      security:
        network_mode: none
        read_only: true
        cap_drop: ["ALL"]
        seccomp_profile: "strict"
      resources:
        memory: "256Mi"
        cpu: "0.5"
      env_from_secrets:
        - github-token
```

---

## Request Filtering

Inspect, modify, or reject MCP requests before they reach servers:

```
┌────────────────────────────────────────────────────────────────────┐
│                    Request Filter Pipeline                          │
│                                                                     │
│  Request ──▶ ┌─────────┐ ──▶ ┌─────────┐ ──▶ ┌─────────┐ ──▶ Server│
│              │ Logging │     │Redaction│     │ Policy  │           │
│              │ Filter  │     │ Filter  │     │ Filter  │           │
│              └─────────┘     └─────────┘     └─────────┘           │
│                                                                     │
│  Response ◀── ┌─────────┐ ◀── ┌─────────┐ ◀── ┌─────────┐ ◀── Server│
│               │Sanitize │     │ Mask    │     │  Size   │           │
│               │ Filter  │     │ Filter  │     │ Filter  │           │
│               └─────────┘     └─────────┘     └─────────┘           │
└────────────────────────────────────────────────────────────────────┘
```

### Filter Types

| Filter | Purpose | Example |
|--------|---------|---------|
| Logging | Record requests for audit | Log all tool calls |
| Redaction | Remove sensitive data before server | Mask credit card numbers |
| Policy | Block requests based on rules | Deny delete operations |
| Sanitize | Clean response before client | Remove internal IDs |
| Mask | Hide sensitive response data | Mask API keys in output |
| Size | Limit response size | Truncate large outputs |

### Filter Configuration

```yaml
filters:
  request:
    - type: policy
      rules:
        - deny:
            tool_pattern: "*:delete_*"
            unless_role: "admin"
        - deny:
            tool_pattern: "filesystem:*"
            path_contains: ["/etc", "/var"]
    - type: redact
      patterns:
        - "\\b\\d{16}\\b"  # Credit cards
        - "password=.*"

  response:
    - type: mask
      fields: ["api_key", "token", "secret"]
    - type: size
      max_bytes: 1048576  # 1MB
```

---

## Workflow Engine

Chain multiple tool calls into workflows:

```
┌────────────────────────────────────────────────────────────────────┐
│                    Workflow: Create PR with Review                  │
│                                                                     │
│  ┌─────────────┐     ┌─────────────┐     ┌─────────────┐          │
│  │   Step 1    │────▶│   Step 2    │────▶│   Step 3    │          │
│  │ github:     │     │ github:     │     │ slack:      │          │
│  │ create_pr   │     │ request_    │     │ send_       │          │
│  │             │     │ review      │     │ message     │          │
│  └─────────────┘     └─────────────┘     └─────────────┘          │
│        │                   │                   │                   │
│        ▼                   ▼                   ▼                   │
│  {pr_url: ...}      {reviewers: ...}    {notified: true}          │
│                                                                     │
│  Output: Combined result from all steps                            │
└────────────────────────────────────────────────────────────────────┘
```

### Workflow Definition

```yaml
workflows:
  create-pr-with-review:
    description: "Create PR, request review, notify team"
    steps:
      - id: create_pr
        tool: github:create_pr
        inputs:
          repo: "{{ input.repo }}"
          title: "{{ input.title }}"
          branch: "{{ input.branch }}"

      - id: request_review
        tool: github:request_review
        inputs:
          pr_url: "{{ steps.create_pr.result.url }}"
          reviewers: "{{ input.reviewers }}"
        depends_on: [create_pr]

      - id: notify
        tool: slack:send_message
        inputs:
          channel: "#dev"
          message: "PR created: {{ steps.create_pr.result.url }}"
        depends_on: [create_pr]

    outputs:
      pr_url: "{{ steps.create_pr.result.url }}"
      reviewers: "{{ steps.request_review.result.reviewers }}"
```

### Workflow Features

| Feature | Description |
|---------|-------------|
| Parallel execution | Steps without dependencies run concurrently |
| Conditional steps | Execute based on previous results |
| Error handling | Continue, retry, or abort on failure |
| Timeout per step | Individual timeouts for each tool call |
| Variable interpolation | Reference previous step outputs |

---

## Secret Management

Secure encrypted storage for sensitive credentials:

```
┌─────────────────────────────────────────────────────────────────┐
│                    Secret Management                              │
│                                                                   │
│  ┌─────────────────┐     ┌─────────────────────────────────┐    │
│  │  Secret Store   │     │      MCP Server Runtime          │    │
│  │                 │     │                                   │    │
│  │  ┌───────────┐  │     │  env:                            │    │
│  │  │ github-   │──┼────▶│    GITHUB_TOKEN: <decrypted>     │    │
│  │  │ token     │  │     │                                   │    │
│  │  └───────────┘  │     │  env:                            │    │
│  │  ┌───────────┐  │     │    DB_PASSWORD: <decrypted>      │    │
│  │  │ db-pass   │──┼────▶│                                   │    │
│  │  └───────────┘  │     │                                   │    │
│  │                 │     └─────────────────────────────────┘    │
│  │  Encrypted at   │                                            │
│  │  rest (AES-256) │                                            │
│  └─────────────────┘                                            │
└─────────────────────────────────────────────────────────────────┘
```

### Secret Configuration

```yaml
secrets:
  encryption:
    key_source: "env:SECRET_ENCRYPTION_KEY"  # or file:/path/to/key
    algorithm: "aes-256-gcm"

  providers:
    - type: file
      path: "/etc/colloid/secrets.enc"
    - type: vault
      address: "https://vault.example.com"
      role: "colloid"
    - type: aws-secrets-manager
      region: "us-east-1"

servers:
  - id: github
    runtime:
      type: container
      env_from_secrets:
        GITHUB_TOKEN: "secrets/github-token"
```

### Secret Features

| Feature | Description |
|---------|-------------|
| Encryption at rest | AES-256-GCM encryption |
| Multiple backends | File, HashiCorp Vault, AWS Secrets Manager |
| Rotation support | Automatic secret rotation |
| Audit trail | Log all secret access |
| Scoped access | Secrets bound to specific servers |

---

## Auto-Config Clients

Generate configurations for popular MCP clients:

```
┌─────────────────────────────────────────────────────────────────┐
│                    Auto-Config Generator                          │
│                                                                   │
│  GET /config/claude-desktop                                       │
│                                                                   │
│  ┌─────────────────────────────────────────────────────────────┐ │
│  │ {                                                            │ │
│  │   "mcpServers": {                                            │ │
│  │     "gateway": {                                             │ │
│  │       "url": "https://gateway.example.com/mcp/sse",          │ │
│  │       "headers": {                                           │ │
│  │         "Authorization": "Bearer {{API_KEY}}"                │ │
│  │       }                                                      │ │
│  │     }                                                        │ │
│  │   }                                                          │ │
│  │ }                                                            │ │
│  └─────────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────────┘
```

### Supported Clients

| Client | Endpoint | Format |
|--------|----------|--------|
| Claude Desktop | `/config/claude-desktop` | JSON |
| Cursor | `/config/cursor` | JSON |
| VS Code | `/config/vscode` | JSON |
| Cline | `/config/cline` | JSON |
| Generic | `/config/generic` | JSON |

### Config Endpoint

```yaml
# GET /config/claude-desktop?token=<api-key>
# Response:
{
  "mcpServers": {
    "colloid": {
      "url": "https://gateway.example.com/mcp/sse",
      "transport": "sse",
      "headers": {
        "Authorization": "Bearer <generated-token>",
        "X-Client-Type": "claude-desktop"
      }
    }
  }
}
```

---

## OpenTelemetry Integration

Distributed tracing and metrics using OpenTelemetry:

```
┌─────────────────────────────────────────────────────────────────┐
│                    Observability Stack                            │
│                                                                   │
│  ┌──────────────┐     ┌──────────────┐     ┌──────────────┐     │
│  │   Traces     │     │   Metrics    │     │    Logs      │     │
│  │              │     │              │     │              │     │
│  │  ┌────────┐  │     │  ┌────────┐  │     │  ┌────────┐  │     │
│  │  │ OTLP   │  │     │  │ OTLP   │  │     │  │ OTLP   │  │     │
│  │  │Exporter│  │     │  │Exporter│  │     │  │Exporter│  │     │
│  │  └────┬───┘  │     │  └────┬───┘  │     │  └────┬───┘  │     │
│  └───────┼──────┘     └───────┼──────┘     └───────┼──────┘     │
│          │                    │                    │             │
│          ▼                    ▼                    ▼             │
│  ┌─────────────────────────────────────────────────────────────┐ │
│  │              OpenTelemetry Collector                         │ │
│  └─────────────────────────────────────────────────────────────┘ │
│          │                    │                    │             │
│          ▼                    ▼                    ▼             │
│      Jaeger/Tempo      Prometheus/Mimir      Loki/Elasticsearch │
└─────────────────────────────────────────────────────────────────┘
```

### Trace Context

```
┌─────────────────────────────────────────────────────────────────┐
│ Trace: tools/call github:create_issue                            │
│                                                                   │
│ ├─ gateway.request           [50ms]                              │
│ │  ├─ auth.validate          [5ms]                               │
│ │  ├─ rbac.check             [2ms]                               │
│ │  ├─ filter.request         [3ms]                               │
│ │  └─ server.call            [35ms]                              │
│ │     ├─ circuit.check       [1ms]                               │
│ │     └─ transport.send      [30ms]                              │
│ └─ audit.log                 [5ms]                               │
└─────────────────────────────────────────────────────────────────┘
```

### OpenTelemetry Configuration

```yaml
telemetry:
  service_name: "colloid"

  traces:
    enabled: true
    exporter: otlp
    endpoint: "http://otel-collector:4317"
    sampling_ratio: 1.0

  metrics:
    enabled: true
    exporter: otlp
    endpoint: "http://otel-collector:4317"
    export_interval: 15s

  logs:
    enabled: true
    exporter: otlp
    endpoint: "http://otel-collector:4317"
```

---

## OAuth 2.1 Authentication

Modern OAuth 2.1 with PKCE and enhanced security:

```
┌─────────────────────────────────────────────────────────────────┐
│                    OAuth 2.1 Flow (PKCE)                          │
│                                                                   │
│  Client                 Gateway              Authorization Server │
│    │                       │                          │           │
│    │── Authorization ─────▶│                          │           │
│    │   (code_challenge)    │── Forward ──────────────▶│           │
│    │                       │                          │           │
│    │◀─────────────────────────── Authorization Code ──│           │
│    │                       │                          │           │
│    │── Token Request ─────▶│                          │           │
│    │   (code_verifier)     │── Token Exchange ───────▶│           │
│    │                       │                          │           │
│    │◀── Access Token ──────│◀── Token Response ───────│           │
│    │    (JWT)              │                          │           │
│                                                                   │
└─────────────────────────────────────────────────────────────────┘
```

### OAuth 2.1 Features

| Feature | Description |
|---------|-------------|
| PKCE Required | Proof Key for Code Exchange mandatory |
| No Implicit Flow | Removed for security |
| Refresh Token Rotation | New refresh token on each use |
| Sender-Constrained Tokens | DPoP (Demonstrating Proof of Possession) |
| Short-lived Access Tokens | 5-15 minute expiry |
| Exact Redirect URI | No pattern matching |

### Authentication Configuration

```yaml
auth:
  oauth2:
    enabled: true
    issuer: "https://auth.example.com"
    client_id: "colloid"

    # OAuth 2.1 requirements
    pkce_required: true
    implicit_flow: false
    refresh_token_rotation: true

    # Token validation
    access_token_lifetime: 300  # 5 minutes
    required_scopes: ["mcp:read", "mcp:execute"]
    audience: "https://gateway.example.com"

    # DPoP (optional)
    dpop:
      enabled: true
      algorithms: ["ES256"]

  # Fallback options
  api_keys:
    enabled: true
    header: "X-API-Key"
```

---

## Resilience Patterns

### Circuit Breaker

Prevents cascading failures when backend servers are unhealthy:

```
┌─────────────────────────────────────────────────────────────┐
│                    Circuit Breaker States                    │
│                                                              │
│   CLOSED ──────(failures >= threshold)────────> OPEN        │
│      │                                            │          │
│      │                                     (timeout elapsed) │
│      │                                            ▼          │
│      │                                        HALF-OPEN      │
│      │     (success)                    (failure) │          │
│      ◀──────────────────────────────────────────────         │
└─────────────────────────────────────────────────────────────┘

Configuration:
  failure_threshold: 5      # Failures before opening
  recovery_timeout: 30s     # Time before half-open
  success_threshold: 3      # Successes to close
```

### Timeout Handling

All external calls have configurable timeouts:

| Operation | Default Timeout |
|-----------|-----------------|
| Tool call | 30s |
| Server initialize | 10s |
| Health check | 5s |

### Retry with Exponential Backoff

```
Attempt 1 → fail → wait 100ms
Attempt 2 → fail → wait 200ms
Attempt 3 → fail → wait 400ms (capped at max_delay)
```

---

## Error Codes

All errors map to JSON-RPC error codes:

| Code | Name | Description |
|------|------|-------------|
| -32700 | Parse Error | Invalid JSON |
| -32600 | Invalid Request | Malformed request |
| -32601 | Method Not Found | Unknown method |
| -32602 | Invalid Params | Invalid parameters |
| -32603 | Internal Error | Server error |
| -32002 | Server Not Initialized | MCP session not ready |
| -32100 | Session Not Found | Gateway session expired |
| -32101 | Server Not Found | Backend server unknown |
| -32102 | Tool Not Found | Tool doesn't exist |
| -32103 | Authorization Denied | RBAC check failed |
| -32104 | Rate Limited | Too many requests |
| -32105 | Timeout | Request timed out |
| -32106 | Circuit Open | Backend unavailable |
| -32107 | Validation Error | Input validation failed |

---

## Input Validation Limits

| Validation | Limit |
|------------|-------|
| Tool name format | `^[a-zA-Z][a-zA-Z0-9_]*:[a-zA-Z][a-zA-Z0-9_]*$` |
| JSON nesting depth | 10 levels max |
| Request body size | 1 MB max |
| URI length | 2048 chars max |
| Path traversal | Blocked |

---

## Technology Stack

| Component | Technology | Rationale |
|-----------|-----------|-----------|
| Language | Rust | Performance, safety, async |
| Async Runtime | Tokio | Industry standard |
| HTTP Server | Axum | Type-safe, tower compatible |
| Serialization | Serde | De facto standard |
| Auth | openidconnect, jsonwebtoken | OAuth 2.1/JWT support |
| Rate Limiting | governor | Token bucket algorithm |
| Telemetry | opentelemetry, tracing | OTLP export, structured logging |
| TLS | rustls | Pure Rust, modern TLS |
| Config | config-rs | Multi-format support |
| Validation | validator | Schema validation |
| Container | bollard | Docker API client |
| Secrets | aes-gcm, ring | Encryption at rest |
| Templates | minijinja | Workflow variable interpolation |

---

## Roadmap

### Phase 1: Core (v0.1.0) - In Progress
- [x] MCP protocol types (JSON-RPC 2.0)
- [x] HTTP/SSE transport
- [x] Session management
- [x] Tool routing (parser)
- [ ] Tool aggregation (tools/list returns empty)
- [x] Process runtime (stdio)
- [ ] Remote runtime (HTTP proxy)
- [x] Basic API key auth
- [x] Health check types
- [ ] Health check executor
- [ ] Input validation (size/depth limits)
- [x] Error code standardization

### Phase 2: Enterprise Security (v0.2.0) - In Progress
- [ ] OAuth 2.1 authentication (PKCE, DPoP)
- [ ] JWT validation
- [x] RBAC implementation
- [x] Rate limiting
- [x] Audit logging
- [ ] Request filtering (policy, redaction)
- [x] Secret management (Memory, Vault, AWS)
- [ ] Idempotency support

### Phase 3: Production Ready (v0.3.0) - In Progress
- [x] Circuit breaker
- [x] Graceful shutdown
- [x] Retry with backoff
- [x] Request timeouts
- [x] Connection pooling
- [x] Configuration validation
- [x] API versioning
- [x] Container runtime (Docker)
- [x] OpenTelemetry config
- [ ] OpenTelemetry instrumentation
- [x] Auto-config clients
- [x] Docker image
- [x] Helm chart

### Phase 4: Advanced Features (v0.4.0) - In Progress
- [x] Workflow engine (core)
- [ ] Workflow handler integration
- [x] Seccomp profile support
- [ ] gVisor isolation
- [x] HashiCorp Vault integration
- [x] AWS Secrets Manager integration
- [x] Kubernetes CRDs
- [ ] Kubernetes operator controller
- [x] Web UI

### Implementation Progress

| Phase | Complete | Total | Progress |
|-------|----------|-------|----------|
| Phase 1 | 7 | 11 | 64% |
| Phase 2 | 4 | 8 | 50% |
| Phase 3 | 11 | 12 | 92% |
| Phase 4 | 6 | 9 | 67% |
| **Total** | **28** | **40** | **70%** |

### Future (if needed)
- Policy engine (CEL)
- WebAssembly sandbox
- Multi-tenancy
- Server catalog/registry UI

---

## References

- [MCP Specification (2025-06-18)](https://modelcontextprotocol.io/specification/2025-06-18)
- [JSON-RPC 2.0 Specification](https://www.jsonrpc.org/specification)
- [OAuth 2.0 / OpenID Connect](https://openid.net/connect/)
