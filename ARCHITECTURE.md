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

---

## System Architecture

```
┌──────────────────────────────────────────────────────────────────────────┐
│                              Colloid                                       │
│                                                                           │
│  ┌─────────────────────────────────────────────────────────────────────┐ │
│  │                    LAYER 1: Ingress                                  │ │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐    │ │
│  │  │ HTTP/SSE   │  │  Security  │  │   Auth     │  │   CORS     │    │ │
│  │  │ Server     │  │  Headers   │  │ API Key    │  │            │    │ │
│  │  └────────────┘  └────────────┘  └────────────┘  └────────────┘    │ │
│  └─────────────────────────────────────────────────────────────────────┘ │
│                                    │                                      │
│  ┌─────────────────────────────────────────────────────────────────────┐ │
│  │                    LAYER 2: Request Processing                       │ │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐    │ │
│  │  │ Inspection │  │  Workflow  │  │  Session   │  │   Input    │    │ │
│  │  │  Engine    │  │  Engine    │  │  Manager   │  │ Validation │    │ │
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
│   ├── colloid-admin/            # Auth, RBAC, audit, metrics, idempotency
│   └── colloid-operator/         # Kubernetes CRDs and operator
```

| Crate | Responsibility |
|-------|----------------|
| `colloid` | HTTP server, request handlers, middleware wiring, client config generator |
| `colloid-core` | MCP protocol types, transport abstractions, session management, routing, request filtering, workflow engine, inspection engine |
| `colloid-server` | Server registry, process/container/remote runtime, health checks, circuit breaker, secret management |
| `colloid-admin` | Authentication (OAuth 2.1), RBAC, audit logging, rate limiting, OpenTelemetry |
| `colloid-operator` | Kubernetes CRDs for McpServer resources |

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
│    │──── initialize ─────────>│                          │      │
│    │                          │──── initialize ─────────>│ (x N)│
│    │                          │<─── capabilities ────────│      │
│    │<─── aggregated caps ─────│                          │      │
│    │                          │                          │      │
│    │──── tools/list ─────────>│                          │      │
│    │                          │──── tools/list ─────────>│ (x N)│
│    │<─── namespaced tools ────│<─── tools ──────────────│      │
│    │                          │                          │      │
│    │──── tools/call ─────────>│                          │      │
│    │     "github:create_pr"   │──── tools/call ─────────>│      │
│    │                          │     "create_pr"          │      │
│    │<─── result ──────────────│<─── result ─────────────│      │
│                                                                 │
└────────────────────────────────────────────────────────────────┘
```

### Tool Aggregation & Namespacing

Multiple servers may have tools with similar names. Gateway namespaces them:

```
Server "github" tool "create_issue" → Gateway exposes "github:create_issue"
Server "gitlab" tool "create_issue" → Gateway exposes "gitlab:create_issue"
```

---

## Security Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                 Layer 1: Network                            │
│  • TLS 1.3 supported                                        │
│  • Request body size limits (1MB)                           │
├─────────────────────────────────────────────────────────────┤
│                 Layer 2: Authentication                     │
│  • API Keys (constant-time comparison)                      │
│  • OAuth 2.1 / JWT support                                  │
│  • Minimum 32-char API keys                                 │
├─────────────────────────────────────────────────────────────┤
│                 Layer 3: Authorization                      │
│  • Role-Based Access Control (RBAC)                         │
│  • Resource-level permissions                               │
│  • Tool execution permissions                               │
├─────────────────────────────────────────────────────────────┤
│                 Layer 4: Rate Limiting                      │
│  • Per-user limits                                          │
│  • Burst protection                                         │
├─────────────────────────────────────────────────────────────┤
│                 Layer 5: Input Validation                   │
│  • JSON schema validation                                   │
│  • Size and depth limits                                    │
│  • SSRF protection for remote runtime                       │
├─────────────────────────────────────────────────────────────┤
│                 Layer 6: Response Security                  │
│  • Security headers (CSP, X-Frame-Options, etc.)            │
│  • No-cache for API responses                               │
├─────────────────────────────────────────────────────────────┤
│                 Layer 7: Audit                              │
│  • All actions logged                                       │
│  • Tool execution tracking                                  │
└─────────────────────────────────────────────────────────────┘
```

### Threat Model

| Threat | Mitigation |
|--------|------------|
| Unauthorized access | API Keys + RBAC |
| Timing attacks | Constant-time comparison for secrets |
| Data leakage | Inspection engine redaction policies |
| Dangerous operations | Policy-based blocking of system tools |
| Rate abuse | Per-user rate limiting |
| SSRF | URL validation, private IP blocking |
| DoS via large payloads | 1MB request body limit |
| Clickjacking | X-Frame-Options: DENY |
| XSS | Content-Security-Policy headers |
| Cascading failure | Circuit breaker |

---

## MCP Call Inspection

The inspection engine provides real-time policy enforcement for all MCP requests:

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         MCP Request Flow                                 │
│                                                                          │
│  Request ──> InspectionEngine ──> Policy Evaluation ──> Actions          │
│                    │                     │                  │            │
│                    │                     │                  ├─> Block    │
│                    │                     │                  ├─> Redact   │
│                    │                     │                  ├─> RateLimit│
│                    │                     │                  ├─> Alert    │
│                    │                     │                  ├─> Log      │
│                    │                     │                  └─> Transform│
│                    │                     │                               │
│                    │                     └──> Metrics                    │
│                    │                                                     │
│                    └──> Audit Logger ──> Event Handlers                  │
└─────────────────────────────────────────────────────────────────────────┘
```

### Inspection Features

| Feature | Description |
|---------|-------------|
| Policy Enforcement | Block, allow, or modify requests based on configurable rules |
| Data Protection | Redact sensitive data from requests and responses |
| Rate Limiting | Control request rates per user, session, tool, or globally |
| Alerting | Send notifications for security-relevant events |
| Audit Logging | Track all inspection events for compliance |
| Metrics | Monitor inspection activity with Prometheus-compatible metrics |

### Pattern Matching

| Matcher | Example | Description |
|---------|---------|-------------|
| Tool | `github:*`, `*:delete*` | Glob patterns for tool names |
| Method | `tools/call` | MCP method matching |
| Role | `admin`, `!restricted` | Role-based conditions |
| Argument | `$.password`, `size > 1MB` | JSON path and size conditions |

See [docs/INSPECTION.md](docs/INSPECTION.md) for complete documentation.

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
| Seccomp profiles | Restrict system calls |
| No privileged mode | Containers run unprivileged |

---

## Workflow Engine

Chain multiple tool calls into workflows:

```
┌────────────────────────────────────────────────────────────────────┐
│                    Workflow: Create PR with Review                  │
│                                                                     │
│  ┌─────────────┐     ┌─────────────┐     ┌─────────────┐          │
│  │   Step 1    │────>│   Step 2    │────>│   Step 3    │          │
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

### Workflow Features

| Feature | Description |
|---------|-------------|
| Parallel execution | Steps without dependencies run concurrently |
| Conditional steps | Execute based on previous results |
| Error handling | Continue, retry, or abort on failure |
| Timeout per step | Individual timeouts for each tool call |
| Variable interpolation | Reference previous step outputs |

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
│      <──────────────────────────────────────────────         │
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
| API key minimum length | 32 characters |

---

## Technology Stack

| Component | Technology | Rationale |
|-----------|-----------|-----------|
| Language | Rust | Performance, safety, async |
| Async Runtime | Tokio | Industry standard |
| HTTP Server | Axum | Type-safe, tower compatible |
| Serialization | Serde | De facto standard |
| Auth | jsonwebtoken, openidconnect | OAuth 2.1/JWT support |
| Telemetry | opentelemetry, tracing | OTLP export, structured logging |
| Container | bollard | Docker API client |
| Crypto | subtle | Constant-time comparisons |

---

## References

- [MCP Specification (2025-06-18)](https://modelcontextprotocol.io/specification/2025-06-18)
- [JSON-RPC 2.0 Specification](https://www.jsonrpc.org/specification)
- [OAuth 2.0 / OpenID Connect](https://openid.net/connect/)
