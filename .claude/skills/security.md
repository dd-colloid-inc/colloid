# Security Skill

Authentication, authorization, and security patterns for Colloid. Use when implementing auth, RBAC, or audit.

> Related: [docs/SECURITY.md](../../docs/SECURITY.md) | [CLAUDE.md](../../CLAUDE.md)

## Quick Reference

| Component | Location | Purpose |
|-----------|----------|---------|
| API Key auth | `colloid-admin/src/auth/api_key.rs` | Key validation |
| JWT auth | `colloid-admin/src/auth/jwt.rs` | Token validation |
| OAuth2/OIDC | `colloid-admin/src/auth/oauth2.rs` | OAuth flows |
| RBAC engine | `colloid-admin/src/rbac/engine.rs` | Permission checks |
| Audit logger | `colloid-admin/src/audit/logger.rs` | Event logging |
| Rate limiter | `colloid-admin/src/rbac/rate_limit.rs` | Request throttling |

## Authentication

### Identity

All auth providers produce an `Identity` with an `auth_method` field for namespace isolation:

```rust
pub struct Identity {
    pub subject: String,         // e.g., "user@example.com"
    pub roles: Vec<String>,      // e.g., ["admin", "developer"]
    pub auth_method: String,     // "api_key", "jwt", or "oauth2"
}
```

### API Key (Services)
```yaml
auth:
  api_keys:
    - key: "mcp_xxx..."  # Min 32 chars
      subject: "service@example.com"
      roles: [admin]
```

Header: `X-API-Key: mcp_xxx...`

### JWT/Bearer (Users)
```yaml
auth:
  jwt:
    issuer: "https://auth.example.com"
    audience: "colloid"
    jwks_uri: "https://auth.example.com/.well-known/jwks.json"
```

Header: `Authorization: Bearer eyJ...`

## Authorization (RBAC)

### Role Configuration
```yaml
rbac:
  roles:
    - name: admin
      permissions:
        - resource: "*"
          actions: ["*"]

    - name: developer
      permissions:
        - resource: "tool:*"
          actions: [list, execute]

    - name: github-only
      permissions:
        - resource: "tool:github:*"
          actions: [execute]
```

### Permission Check
```rust
// In handler
if !rbac.can_execute_tool(&identity, &tool_name) {
    return Err(AuthError::Forbidden);
}
```

### Resource Patterns
- `*` → All resources
- `tool:*` → All tools
- `tool:github:*` → All GitHub tools
- `tool:github:create_issue` → Specific tool

## Rate Limiting

```yaml
rate_limit:
  requests_per_minute: 60
  burst: 10
```

Uses token bucket algorithm. Rate limiter keys are **namespaced per auth method** to prevent cross-method bucket sharing:

```rust
// Key format: "{auth_method}:{subject}"
let rate_key = format!("{}:{}", identity.auth_method, identity.subject);
```

This ensures `api_key:service@example.com` and `jwt:service@example.com` have separate rate limits.

## Idempotency

Idempotency keys are **scoped per user** to prevent cross-user cache poisoning:

```rust
// Key format: "{subject}:{idempotency_key}"
let idempotency_key = format!("{}:{}", identity.subject, raw_key);
```

The `IdempotencyStore` evicts oldest 10% of entries when at capacity after TTL cleanup.

## Audit Logging

Uses `tokio::sync::mpsc` (bounded channel, capacity 1024) for async audit event processing:

```rust
audit.log_tool_call(&identity.subject, &tool_name, AuditOutcome::Success);
```

Events: `auth.success`, `auth.failure`, `tool.execute`, `tool.denied`, `rate.limited`

## Security Headers

Applied automatically via middleware:
- `X-Content-Type-Options: nosniff`
- `X-Frame-Options: DENY`
- `Content-Security-Policy: default-src 'none'`
- `Cache-Control: no-store`

## SSRF Protection

Remote runtime uses **fail-closed** DNS resolution. If hostname cannot be resolved, the connection is rejected (not allowed):

```rust
// WRONG: warn and allow on DNS failure
// CORRECT: return error on DNS failure (fail-closed)
Err(e) => {
    return Err(ServerError::Config(format!(
        "SSRF protection: failed to resolve hostname '{}': {}", host, e
    )));
}
```

## Process Runtime Isolation

Process runtime **clears environment** before setting configured env vars to prevent leaking gateway secrets:

```rust
Command::new(&config.command)
    .args(&config.args)
    .env_clear()        // Clear all inherited env vars
    .envs(&config.env)  // Set only configured vars
```

## Secret Management

- `encryption_key` is **required** when `secrets.enabled = true` (validated at startup)
- `FileProvider` uses **atomic file writes** (write to `.tmp` then `fs::rename()`)
- Plaintext `encryption_key` and `vault_token` in config emit deprecation warnings at startup

## Key Security Rules

1. **Constant-time comparison** for secrets
2. **Never log** tokens, keys, or passwords
3. **Validate input** with size/depth limits
4. **RBAC check** before tool execution
5. **TLS required** in production
6. **Fail-closed** on SSRF DNS resolution failure
7. **env_clear()** before setting process env vars
8. **Scoped keys** for rate limiting and idempotency (per user/auth method)
9. **Encryption key required** when secrets are enabled

## Middleware Order

```
Request → Auth → RateLimit → RBAC → Handler → Audit → Response
```

## Checklist

- [ ] API keys min 32 characters
- [ ] JWT issuer/audience validated
- [ ] RBAC roles follow least-privilege
- [ ] Rate limiting enabled (namespaced per auth method)
- [ ] Idempotency keys scoped per user
- [ ] Audit logging for all auth events (via tokio::sync::mpsc)
- [ ] Security headers present
- [ ] No secrets in logs
- [ ] SSRF protection fail-closed on DNS failure
- [ ] Process runtime uses `env_clear()` before `envs()`
- [ ] `encryption_key` required when secrets enabled
- [ ] FileProvider uses atomic file writes
