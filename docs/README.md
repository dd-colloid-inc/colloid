# Colloid Documentation

Comprehensive documentation for Colloid - MCP Gateway.

## Table of Contents

| Document | Description |
|----------|-------------|
| [Configuration](CONFIGURATION.md) | All configuration options and examples |
| [Runtimes](RUNTIMES.md) | Process, Container, and Remote runtime types |
| [Security](SECURITY.md) | Authentication, authorization, and security features |
| [API Reference](API.md) | HTTP endpoints and MCP protocol methods |
| [Examples](EXAMPLES.md) | Client examples (curl, Python sync/async) |
| [Workflows](WORKFLOWS.md) | Workflow engine and orchestration |
| [Observability](OBSERVABILITY.md) | Metrics, tracing, and logging |
| [Deployment](DEPLOYMENT.md) | Docker, Kubernetes, and production deployment |
| [Inspection](INSPECTION.md) | MCP call inspection, policy enforcement, audit logging |

## Quick Navigation

### Getting Started
- [Installation](../README.md#build)
- [Quick Start](../README.md#quick-start)
- [Basic Configuration](CONFIGURATION.md#basic-configuration)
- [Client Examples](EXAMPLES.md)

### Core Concepts
- [How Colloid Works](RUNTIMES.md#architecture)
- [Tool Namespacing](API.md#tool-namespacing)
- [Session Management](API.md#session-lifecycle)

### Security
- [API Key Authentication](SECURITY.md#api-key-authentication)
- [Role-Based Access Control](SECURITY.md#rbac)
- [Rate Limiting](SECURITY.md#rate-limiting)
- [MCP Call Inspection](INSPECTION.md)
- [Container Isolation](RUNTIMES.md#container-runtime)

### Operations
- [Docker Deployment](DEPLOYMENT.md#docker)
- [Kubernetes Deployment](DEPLOYMENT.md#kubernetes)
- [Health Checks](API.md#health-endpoints)
- [Monitoring](DEPLOYMENT.md#monitoring)

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────────────┐
│                           Clients                                    │
│         Claude Desktop  │  Cursor  │  Custom Apps                   │
└────────────────────────────────┬────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────────┐
│                        Colloid Gateway                               │
│                                                                      │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐  ┌────────────┐ │
│  │    Auth     │  │    RBAC     │  │ Rate Limit  │  │ Inspection │ │
│  └─────────────┘  └─────────────┘  └─────────────┘  └────────────┘ │
│                                                                      │
│  ┌─────────────────────────────────────────────────────────────────┐│
│  │                      Tool Router                                 ││
│  │         github:create_issue → GitHub Server                      ││
│  │         slack:send_message  → Slack Server                       ││
│  └─────────────────────────────────────────────────────────────────┘│
│                                                                      │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐                 │
│  │   Process   │  │  Container  │  │   Remote    │                 │
│  │   Runtime   │  │   Runtime   │  │   Runtime   │                 │
│  └─────────────┘  └─────────────┘  └─────────────┘                 │
└─────────────────────────────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────────┐
│                         MCP Servers                                  │
│       GitHub  │  Slack  │  Filesystem  │  Database  │  Custom       │
└─────────────────────────────────────────────────────────────────────┘
```

## Related Documents

- [README.md](../README.md) - Project overview and quick start
- [ARCHITECTURE.md](../ARCHITECTURE.md) - Technical architecture details
- [CLAUDE.md](../CLAUDE.md) - Developer guide and code patterns
- [INDEX.md](../INDEX.md) - Full documentation index
