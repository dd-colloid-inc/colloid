# Colloid vs Obot vs ToolHive

Comparison of Colloid with other MCP platforms.

## Overview

| Aspect | Colloid | Obot | ToolHive |
|--------|---------|------|----------|
| **Language** | Rust | Go | Go |
| **Focus** | Lightweight Gateway | Enterprise Platform | Security Platform |
| **License** | Apache 2.0 | Apache 2.0 | Apache 2.0 |

---

## MCP Management

| Feature | Colloid | Obot | ToolHive |
|---------|:-------:|:----:|:--------:|
| Tool Aggregation | ✅ | ✅ | ✅ |
| Tool Namespacing | ✅ `server:tool` | - | - |
| MCP Registry | - | ✅ | ✅ |
| Server Hosting | ✅ | ✅ | ✅ |
| Workflow Engine | ✅ | ✅ | - |
| Multi-tenant | - | ✅ | ✅ |
| MCP Call Inspection | - | ✅ | ✅ |

---

## Security

| Feature | Colloid | Obot | ToolHive |
|---------|:-------:|:----:|:--------:|
| API Key Auth | ✅ | ✅ | ✅ |
| OAuth 2.1 / OIDC | ✅ | ✅ | ✅ |
| RBAC | ✅ | ✅ | ✅ |
| Rate Limiting | ✅ | ✅ | ✅ |
| Audit Logging | ✅ | ✅ | ✅ |
| Container Isolation | ✅ | ✅ | ✅ |
| Secret Encryption | ✅ AES-GCM | ✅ | ✅ |
| SSRF Protection | ✅ | - | - |
| Provenance Signing | - | - | ✅ |

---

## Resilience

| Feature | Colloid | Obot | ToolHive |
|---------|:-------:|:----:|:--------:|
| Circuit Breaker | ✅ | - | - |
| Retry + Backoff | ✅ | - | - |
| Timeout Handling | ✅ | - | - |
| Health Checks | ✅ | ✅ | ✅ |

---

## Observability

| Feature | Colloid | Obot | ToolHive |
|---------|:-------:|:----:|:--------:|
| OpenTelemetry | ✅ | - | ✅ |
| Prometheus | ✅ | - | ✅ |
| Structured Logging | ✅ | ✅ | ✅ |

---

## Deployment

| Feature | Colloid | Obot | ToolHive |
|---------|:-------:|:----:|:--------:|
| Docker | ✅ | ✅ | ✅ |
| Kubernetes | ✅ | ✅ | ✅ |
| K8s Operator | ✅ | - | ✅ |
| Desktop Portal | - | - | ✅ |

---

## Runtime Support

| Runtime | Colloid | Obot | ToolHive |
|---------|:-------:|:----:|:--------:|
| Process (stdio) | ✅ | ✅ | - |
| Container (Docker) | ✅ | ✅ | ✅ |
| Container (Podman) | - | - | ✅ |
| Remote (HTTP) | ✅ | ✅ | - |

---

## When to Use

### Colloid

- Lightweight MCP gateway with high performance
- Need resilience patterns (circuit breaker, retry)
- Horizontal scaling without coordination
- Rust ecosystem

### Obot

- Full enterprise platform
- Need MCP Registry with role-based discovery
- Multi-tenant with user management
- MCP call inspection for governance

### ToolHive

- Security-first approach
- Need provenance verification and signing
- Multi-runtime (Docker + Podman)
- Desktop portal for end-users

---

## References

- [Obot GitHub](https://github.com/obot-platform/obot)
- [ToolHive GitHub](https://github.com/stacklok/toolhive)
- [KrakenD](https://github.com/krakend/krakend-ce) - Stateless gateway inspiration
