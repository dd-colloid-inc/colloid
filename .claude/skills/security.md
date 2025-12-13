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

Uses token bucket algorithm per-user.

## Audit Logging

```rust
audit.log_tool_call(
    &identity,
    &tool_name,
    AuditOutcome::Success,
    &request_id,
);
```

Events: `auth.success`, `auth.failure`, `tool.execute`, `tool.denied`, `rate.limited`

## Security Headers

Applied automatically via middleware:
- `X-Content-Type-Options: nosniff`
- `X-Frame-Options: DENY`
- `Content-Security-Policy: default-src 'none'`
- `Cache-Control: no-store`

## Key Security Rules

1. **Constant-time comparison** for secrets
2. **Never log** tokens, keys, or passwords
3. **Validate input** with size/depth limits
4. **RBAC check** before tool execution
5. **TLS required** in production

## Middleware Order

```
Request → Auth → RateLimit → RBAC → Handler → Audit → Response
```

## Checklist

- [ ] API keys min 32 characters
- [ ] JWT issuer/audience validated
- [ ] RBAC roles follow least-privilege
- [ ] Rate limiting enabled
- [ ] Audit logging for all auth events
- [ ] Security headers present
- [ ] No secrets in logs
