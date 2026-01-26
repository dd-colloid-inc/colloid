# Security Policy

## Supported Versions

| Version | Supported          |
| ------- | ------------------ |
| 0.1.x   | :white_check_mark: |

## Reporting a Vulnerability

We take the security of Colloid seriously. If you believe you have found a security vulnerability, please report it to us as described below.

### How to Report

**Please do not report security vulnerabilities through public GitHub issues.**

Instead, please report them via email to: **colloid@users.noreply.github.com**

Please include the following information:

- Type of issue (e.g., buffer overflow, SQL injection, cross-site scripting, etc.)
- Full paths of source file(s) related to the issue
- Location of the affected source code (tag/branch/commit or direct URL)
- Step-by-step instructions to reproduce the issue
- Proof-of-concept or exploit code (if possible)
- Impact of the issue, including how an attacker might exploit it

### Response Timeline

- **Initial Response**: Within 48 hours
- **Status Update**: Within 7 days
- **Resolution Target**: Within 90 days (depending on complexity)

### What to Expect

1. **Acknowledgment**: We will acknowledge receipt of your vulnerability report
2. **Communication**: We will keep you informed of the progress
3. **Credit**: We will credit you in the security advisory (unless you prefer to remain anonymous)

## Security Best Practices

When deploying Colloid in production:

### Authentication
- Use API keys with at least 32 characters
- Rotate API keys regularly
- Never commit API keys to version control

### Network
- Always use TLS/HTTPS in production
- Configure proper firewall rules
- Use private networks for internal MCP servers

### Configuration
- Use environment variables for secrets
- Set appropriate rate limits
- Enable audit logging
- Review RBAC permissions regularly

### Container Runtime
- Use read-only containers when possible
- Set memory and CPU limits
- Use network isolation for untrusted servers
- Drop unnecessary Linux capabilities

## Security Features

Colloid includes several security features:

- **API Key Authentication**: Minimum 32 characters, constant-time comparison
- **RBAC**: Role-based access control for tools and resources
- **Rate Limiting**: Per-user request limits
- **SSRF Protection**: Blocks private IPs and cloud metadata endpoints
- **Security Headers**: CSP, X-Frame-Options, X-Content-Type-Options
- **Audit Logging**: Track all security-relevant events
- **Inspection Engine**: Policy-based request filtering and redaction

## Acknowledgments

We thank the following individuals for responsibly disclosing security issues:

*No security issues reported yet.*
