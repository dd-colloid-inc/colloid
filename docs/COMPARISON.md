# Colloid vs Obot vs ToolHive

Perbandingan Colloid dengan platform MCP lainnya.

## Overview

| Aspek | Colloid | Obot | ToolHive |
|-------|---------|------|----------|
| **Bahasa** | Rust | Go | Go |
| **Fokus** | Lightweight Gateway | Enterprise Platform | Security Platform |
| **Lisensi** | Apache 2.0 | Apache 2.0 | Apache 2.0 |

---

## MCP Management

| Fitur | Colloid | Obot | ToolHive |
|-------|:-------:|:----:|:--------:|
| Tool Aggregation | ✅ | ✅ | ✅ |
| Tool Namespacing | ✅ `server:tool` | - | - |
| MCP Registry | - | ✅ | ✅ |
| Server Hosting | ✅ | ✅ | ✅ |
| Workflow Engine | ✅ | ✅ | - |
| Multi-tenant | - | ✅ | ✅ |
| MCP Call Inspection | - | ✅ | ✅ |

---

## Security

| Fitur | Colloid | Obot | ToolHive |
|-------|:-------:|:----:|:--------:|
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

| Fitur | Colloid | Obot | ToolHive |
|-------|:-------:|:----:|:--------:|
| Circuit Breaker | ✅ | - | - |
| Retry + Backoff | ✅ | - | - |
| Timeout Handling | ✅ | - | - |
| Health Checks | ✅ | ✅ | ✅ |

---

## Observability

| Fitur | Colloid | Obot | ToolHive |
|-------|:-------:|:----:|:--------:|
| OpenTelemetry | ✅ | - | ✅ |
| Prometheus | ✅ | - | ✅ |
| Structured Logging | ✅ | ✅ | ✅ |

---

## Deployment

| Fitur | Colloid | Obot | ToolHive |
|-------|:-------:|:----:|:--------:|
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

## Kapan Menggunakan

### Colloid

- Gateway MCP ringan dengan performa tinggi
- Butuh resilience patterns (circuit breaker, retry)
- Horizontal scaling tanpa koordinasi
- Rust ecosystem

### Obot

- Enterprise platform lengkap
- Butuh MCP Registry dengan role-based discovery
- Multi-tenant dengan user management
- MCP call inspection untuk governance

### ToolHive

- Security-first approach
- Butuh provenance verification dan signing
- Multi-runtime (Docker + Podman)
- Desktop portal untuk end-users

---

## Referensi

- [Obot GitHub](https://github.com/obot-platform/obot)
- [ToolHive GitHub](https://github.com/stacklok/toolhive)
- [KrakenD](https://github.com/krakend/krakend-ce) - Stateless gateway inspiration
