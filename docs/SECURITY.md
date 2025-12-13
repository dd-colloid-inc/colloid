# Security Guide

Comprehensive security documentation for Colloid MCP Gateway.

## Security Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                         Security Layers                              │
├─────────────────────────────────────────────────────────────────────┤
│  Layer 1: Network                                                    │
│  ├── TLS 1.3 encryption                                             │
│  ├── Request body size limits (1MB)                                 │
│  └── Security headers                                                │
├─────────────────────────────────────────────────────────────────────┤
│  Layer 2: Authentication                                             │
│  ├── API Key (simple, service-to-service)                           │
│  ├── JWT/OIDC (user authentication)                                 │
│  ├── OAuth 2.1 + PKCE (authorization code flow)                     │
│  └── DPoP (sender-constrained tokens)                               │
├─────────────────────────────────────────────────────────────────────┤
│  Layer 3: Authorization                                              │
│  ├── Role-Based Access Control (RBAC)                               │
│  ├── Tool-level permissions                                          │
│  └── Server-level permissions                                        │
├─────────────────────────────────────────────────────────────────────┤
│  Layer 4: Rate Limiting                                              │
│  ├── Per-user limits                                                 │
│  └── Burst protection                                                │
├─────────────────────────────────────────────────────────────────────┤
│  Layer 5: Input Validation                                           │
│  ├── JSON schema validation                                          │
│  ├── Size and depth limits                                           │
│  └── Tool name format validation                                     │
├─────────────────────────────────────────────────────────────────────┤
│  Layer 6: Audit Logging                                              │
│  ├── All authentication attempts                                     │
│  ├── All tool executions                                             │
│  └── All authorization decisions                                     │
└─────────────────────────────────────────────────────────────────────┘
```

---

## API Key Authentication

### Configuration

```yaml
auth:
  api_keys:
    # Admin user with full access
    - key: "mcp_admin_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
      subject: "admin@example.com"
      roles:
        - admin

    # Developer with limited access
    - key: "mcp_dev_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
      subject: "developer@example.com"
      roles:
        - developer

    # Read-only service account
    - key: "mcp_svc_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
      subject: "service@example.com"
      roles:
        - viewer
```

### Requirements

| Requirement | Value | Reason |
|-------------|-------|--------|
| Minimum length | 32 characters | 256 bits of entropy |
| Character set | Alphanumeric + symbols | Increased entropy |
| Storage | Hashed (Argon2) | Secure at rest |
| Comparison | Constant-time | Prevent timing attacks |

### Generating Secure Keys

```bash
# Using OpenSSL
openssl rand -hex 32

# Using /dev/urandom
head -c 32 /dev/urandom | base64

# Recommended format: prefix_random
# mcp_admin_a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6
```

### Usage

```bash
# Header-based authentication
curl -X POST http://localhost:3001/mcp \
  -H "X-API-Key: mcp_admin_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
```

### Implementation

```rust
// Constant-time comparison prevents timing attacks
pub fn validate(&self, key: &str) -> Result<Identity, AuthError> {
    // Key format: prefix_id_secret
    if key.len() < 32 {
        return Err(AuthError::InvalidKeyFormat);
    }

    for stored_key in &self.keys {
        // Constant-time comparison
        if constant_time_eq(key.as_bytes(), stored_key.key.as_bytes()) {
            return Ok(stored_key.identity.clone());
        }
    }
    
    Err(AuthError::InvalidKey)
}
```

---

## JWT Authentication

JSON Web Token authentication for user-based access.

### Configuration

```yaml
auth:
  jwt:
    enabled: true
    issuer: "https://auth.example.com"
    audience: "colloid-gateway"
    algorithms: ["RS256", "ES256"]
    
    # JWKS endpoint for key rotation
    jwks_uri: "https://auth.example.com/.well-known/jwks.json"
    jwks_refresh_interval: 3600  # seconds
    
    # Or static public key
    # public_key_pem: |
    #   -----BEGIN PUBLIC KEY-----
    #   ...
    #   -----END PUBLIC KEY-----
    
    # Required claims
    required_claims:
      - sub
      - exp
      - iat
    
    # Map JWT claims to roles
    roles_claim: "roles"  # or "groups", "permissions"
```

### Usage

```bash
curl -X POST http://localhost:3001/mcp \
  -H "Authorization: Bearer eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9..." \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
```

### JWT Claims

```json
{
  "iss": "https://auth.example.com",
  "sub": "user@example.com",
  "aud": "colloid-gateway",
  "exp": 1702483200,
  "iat": 1702479600,
  "roles": ["developer", "github-user"]
}
```

### Implementation

```rust
pub struct JwtValidator {
    decoding_keys: Vec<DecodingKey>,
    validation: Validation,
}

impl JwtValidator {
    pub fn validate(&self, token: &str) -> Result<Identity, AuthError> {
        let token_data = decode::<Claims>(
            token,
            &self.decoding_keys[0],
            &self.validation
        )?;
        
        // Validate issuer
        if token_data.claims.iss != self.config.issuer {
            return Err(AuthError::InvalidIssuer);
        }
        
        // Validate audience
        if !token_data.claims.aud.contains(&self.config.audience) {
            return Err(AuthError::InvalidAudience);
        }
        
        // Check expiration
        if token_data.claims.exp < Utc::now().timestamp() {
            return Err(AuthError::TokenExpired);
        }
        
        Ok(Identity {
            subject: token_data.claims.sub,
            roles: token_data.claims.roles,
            ..Default::default()
        })
    }
}
```

---

## OAuth 2.1 + PKCE

OAuth 2.1 with Proof Key for Code Exchange for secure authorization flows.

### What's New in OAuth 2.1

| Feature | OAuth 2.0 | OAuth 2.1 |
|---------|-----------|-----------|
| PKCE | Optional | **Required** |
| Implicit flow | Allowed | **Removed** |
| Password grant | Allowed | **Removed** |
| Refresh token rotation | Optional | **Recommended** |
| Bearer tokens | Default | DPoP supported |

### Configuration

```yaml
auth:
  oauth2:
    enabled: true
    
    # Identity Provider
    issuer: "https://auth.example.com"
    
    # Client credentials
    client_id: "colloid-gateway"
    client_secret: "${OAUTH_CLIENT_SECRET}"  # Optional for public clients
    
    # PKCE (required in OAuth 2.1)
    pkce:
      enabled: true
      challenge_method: "S256"  # SHA-256
    
    # Token settings
    access_token_lifetime: 3600      # 1 hour
    refresh_token_lifetime: 604800   # 7 days
    refresh_token_rotation: true     # Issue new refresh token on use
    
    # Scopes
    required_scopes:
      - "openid"
      - "profile"
      - "mcp:tools"
    
    # Endpoints (auto-discovered from issuer if OIDC)
    authorization_endpoint: "https://auth.example.com/authorize"
    token_endpoint: "https://auth.example.com/token"
    userinfo_endpoint: "https://auth.example.com/userinfo"
```

### Authorization Code Flow with PKCE

```
┌──────────┐                              ┌──────────┐                              ┌──────────┐
│  Client  │                              │ Colloid  │                              │   IdP    │
└────┬─────┘                              └────┬─────┘                              └────┬─────┘
     │                                         │                                         │
     │ 1. Generate code_verifier (random)      │                                         │
     │    code_challenge = SHA256(verifier)    │                                         │
     │                                         │                                         │
     │ 2. GET /authorize?                      │                                         │
     │    response_type=code&                  │                                         │
     │    client_id=...&                       │                                         │
     │    code_challenge=...&                  │                                         │
     │    code_challenge_method=S256           │                                         │
     │─────────────────────────────────────────┼────────────────────────────────────────>│
     │                                         │                                         │
     │                                         │                    3. User authenticates │
     │                                         │                                         │
     │<────────────────────────────────────────┼─────────────────────────────────────────│
     │ 4. Redirect with authorization_code     │                                         │
     │                                         │                                         │
     │ 5. POST /token                          │                                         │
     │    grant_type=authorization_code&       │                                         │
     │    code=...&                            │                                         │
     │    code_verifier=...                    │                                         │
     │─────────────────────────────────────────┼────────────────────────────────────────>│
     │                                         │                                         │
     │<────────────────────────────────────────┼─────────────────────────────────────────│
     │ 6. access_token + refresh_token         │                                         │
     │                                         │                                         │
     │ 7. Request with Bearer token            │                                         │
     │────────────────────────────────────────>│                                         │
     │                                         │ 8. Validate token                       │
     │                                         │────────────────────────────────────────>│
     │<────────────────────────────────────────│                                         │
     │ 9. Response                             │                                         │
```

### Implementation

```rust
pub struct OAuth2Provider {
    client: CoreClient,
    config: OAuth2Config,
}

impl OAuth2Provider {
    pub fn authorize_url(&self) -> (String, CsrfToken, PkceCodeVerifier) {
        // Generate PKCE challenge
        let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
        
        let (url, csrf_token, _) = self.client
            .authorize_url(CsrfToken::new_random, Nonce::new_random)
            .add_scope(Scope::new("openid".to_string()))
            .add_scope(Scope::new("mcp:tools".to_string()))
            .set_pkce_challenge(pkce_challenge)
            .url();
        
        (url.to_string(), csrf_token, pkce_verifier)
    }
    
    pub async fn exchange_code(
        &self,
        code: AuthorizationCode,
        pkce_verifier: PkceCodeVerifier,
    ) -> Result<TokenSet, AuthError> {
        let token_response = self.client
            .exchange_code(code)
            .set_pkce_verifier(pkce_verifier)
            .request_async(async_http_client)
            .await?;
        
        Ok(TokenSet {
            access_token: token_response.access_token().secret().clone(),
            refresh_token: token_response.refresh_token().map(|t| t.secret().clone()),
            expires_in: token_response.expires_in(),
        })
    }
}
```

---

## DPoP (Demonstrating Proof of Possession)

DPoP provides sender-constrained tokens that are bound to a specific client.

### Why DPoP?

| Problem with Bearer Tokens | DPoP Solution |
|---------------------------|---------------|
| Token theft = full access | Token bound to client's key |
| Replay attacks possible | Each request has unique proof |
| No sender verification | Cryptographic proof of possession |

### How DPoP Works

```
┌──────────────────────────────────────────────────────────────────────┐
│                         DPoP Flow                                     │
│                                                                       │
│  1. Client generates key pair (one-time or per-session)              │
│     ┌─────────────────┐                                              │
│     │ Private Key     │  (kept secret)                               │
│     │ Public Key      │  (sent in DPoP proof)                        │
│     └─────────────────┘                                              │
│                                                                       │
│  2. Client creates DPoP proof JWT:                                   │
│     ┌─────────────────────────────────────────────────────────────┐  │
│     │ Header: { "typ": "dpop+jwt", "alg": "ES256", "jwk": {...} } │  │
│     │ Payload: {                                                   │  │
│     │   "jti": "unique-id",                                        │  │
│     │   "htm": "POST",                                             │  │
│     │   "htu": "https://gateway/mcp",                              │  │
│     │   "iat": 1702483200                                          │  │
│     │ }                                                            │  │
│     │ Signature: (signed with private key)                         │  │
│     └─────────────────────────────────────────────────────────────┘  │
│                                                                       │
│  3. Request with DPoP token:                                         │
│     Authorization: DPoP <access_token>                               │
│     DPoP: <dpop_proof_jwt>                                           │
│                                                                       │
│  4. Server validates:                                                │
│     - DPoP proof signature                                           │
│     - Token is bound to proof's public key                           │
│     - htm/htu match request                                          │
│     - jti is unique (replay protection)                              │
│                                                                       │
└──────────────────────────────────────────────────────────────────────┘
```

### Configuration

```yaml
auth:
  oauth2:
    enabled: true
    issuer: "https://auth.example.com"
    
    dpop:
      enabled: true
      
      # Supported algorithms
      algorithms: ["ES256", "ES384", "RS256"]
      
      # Proof lifetime
      max_age: 300  # 5 minutes
      
      # Nonce for replay protection
      require_nonce: true
      nonce_lifetime: 300
      
      # Token binding
      require_ath: true  # Access token hash in proof
```

### Usage

```bash
# 1. Generate DPoP proof
DPOP_PROOF=$(generate_dpop_proof \
  --method POST \
  --url "http://localhost:3001/mcp" \
  --access-token "$ACCESS_TOKEN")

# 2. Request with DPoP
curl -X POST http://localhost:3001/mcp \
  -H "Authorization: DPoP $ACCESS_TOKEN" \
  -H "DPoP: $DPOP_PROOF" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
```

### DPoP Proof Structure

```json
{
  "header": {
    "typ": "dpop+jwt",
    "alg": "ES256",
    "jwk": {
      "kty": "EC",
      "crv": "P-256",
      "x": "...",
      "y": "..."
    }
  },
  "payload": {
    "jti": "550e8400-e29b-41d4-a716-446655440000",
    "htm": "POST",
    "htu": "http://localhost:3001/mcp",
    "iat": 1702483200,
    "ath": "fUHyO2r2Z3DZ53EsNrWBb0xWXoaNy59IiKCAqksmQEo"
  }
}
```

### Implementation

```rust
pub struct DPoPValidator {
    config: DPoPConfig,
    nonce_store: NonceStore,
}

impl DPoPValidator {
    pub fn validate(
        &self,
        dpop_proof: &str,
        access_token: &str,
        method: &str,
        uri: &str,
    ) -> Result<DPoPClaims, AuthError> {
        // Decode without verification first to get JWK
        let header = decode_header(dpop_proof)?;
        
        // Verify typ
        if header.typ != Some("dpop+jwt".to_string()) {
            return Err(AuthError::InvalidDPoPType);
        }
        
        // Extract JWK from header
        let jwk = header.jwk.ok_or(AuthError::MissingJWK)?;
        let decoding_key = DecodingKey::from_jwk(&jwk)?;
        
        // Verify signature
        let claims = decode::<DPoPClaims>(dpop_proof, &decoding_key, &self.validation)?;
        
        // Verify htm (HTTP method)
        if claims.htm != method {
            return Err(AuthError::DPoPMethodMismatch);
        }
        
        // Verify htu (HTTP URI)
        if claims.htu != uri {
            return Err(AuthError::DPoPUriMismatch);
        }
        
        // Verify iat (not too old)
        let now = Utc::now().timestamp();
        if now - claims.iat > self.config.max_age as i64 {
            return Err(AuthError::DPoPExpired);
        }
        
        // Verify jti (replay protection)
        if !self.nonce_store.check_and_store(&claims.jti) {
            return Err(AuthError::DPoPReplay);
        }
        
        // Verify ath (access token hash) if present
        if let Some(ath) = &claims.ath {
            let expected_ath = base64url_encode(&sha256(access_token.as_bytes()));
            if ath != &expected_ath {
                return Err(AuthError::DPoPTokenMismatch);
            }
        }
        
        // Verify token is bound to this JWK
        self.verify_token_binding(access_token, &jwk)?;
        
        Ok(claims)
    }
}
```

---

## OpenID Connect (OIDC)

Full OIDC support for enterprise identity providers.

### Configuration

```yaml
auth:
  oidc:
    enabled: true
    
    # Provider discovery
    issuer: "https://auth.example.com"
    # Auto-discovers: authorization_endpoint, token_endpoint, jwks_uri, etc.
    
    # Client credentials
    client_id: "colloid-gateway"
    client_secret: "${OIDC_CLIENT_SECRET}"
    
    # Scopes
    scopes:
      - openid
      - profile
      - email
      - groups
    
    # Claims mapping
    claims_mapping:
      subject: "sub"
      email: "email"
      name: "name"
      roles: "groups"  # or "roles", "permissions"
    
    # Token validation
    validate_at_hash: true
    validate_nonce: true
```

### Supported Providers

| Provider | Configuration |
|----------|---------------|
| Auth0 | `issuer: "https://your-tenant.auth0.com"` |
| Okta | `issuer: "https://your-org.okta.com"` |
| Keycloak | `issuer: "https://keycloak.example.com/realms/your-realm"` |
| Azure AD | `issuer: "https://login.microsoftonline.com/{tenant}/v2.0"` |
| Google | `issuer: "https://accounts.google.com"` |

---

## Authentication Methods Comparison

| Method | Use Case | Security Level | Complexity |
|--------|----------|----------------|------------|
| API Key | Service-to-service, CLI | Medium | Simple |
| JWT | User authentication | High | Medium |
| OAuth 2.1 + PKCE | Web/mobile apps | High | Medium |
| OAuth 2.1 + DPoP | High-security apps | Very High | Complex |
| OIDC | Enterprise SSO | High | Medium |

### Decision Matrix

```
┌─────────────────────────────────────────────────────────────────────┐
│                    Which Auth Method to Use?                         │
├─────────────────────────────────────────────────────────────────────┤
│                                                                      │
│  Service-to-service (backend)?                                       │
│  └── Yes → API Key                                                   │
│                                                                      │
│  User-facing application?                                            │
│  ├── Web SPA → OAuth 2.1 + PKCE                                     │
│  ├── Mobile app → OAuth 2.1 + PKCE                                  │
│  ├── Server-side web → OAuth 2.1 (confidential client)              │
│  └── High-security → OAuth 2.1 + DPoP                               │
│                                                                      │
│  Enterprise with existing IdP?                                       │
│  └── Yes → OIDC with your IdP                                       │
│                                                                      │
│  Simple JWT validation only?                                         │
│  └── Yes → JWT (stateless validation)                               │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

---

## Multi-Provider Configuration

```yaml
auth:
  # Multiple providers can be enabled simultaneously
  
  api_keys:
    enabled: true
    keys:
      - key: "mcp_svc_xxx"
        subject: "service-account"
        roles: [service]
  
  jwt:
    enabled: true
    issuer: "https://internal-auth.example.com"
    audience: "colloid"
  
  oidc:
    enabled: true
    issuer: "https://okta.example.com"
    client_id: "colloid"
  
  oauth2:
    enabled: true
    issuer: "https://auth0.example.com"
    dpop:
      enabled: true

  # Authentication order (first match wins)
  order:
    - dpop      # Check DPoP header first
    - bearer    # Then Bearer token (JWT/OAuth)
    - api_key   # Finally API key
```

---

## Role-Based Access Control (RBAC)

### Role Hierarchy

```
┌─────────────────────────────────────────────────────────────────────┐
│                         Role Hierarchy                               │
│                                                                      │
│                           ┌─────────┐                               │
│                           │  admin  │                               │
│                           │   *:*   │                               │
│                           └────┬────┘                               │
│                                │                                     │
│              ┌─────────────────┼─────────────────┐                  │
│              ▼                 ▼                 ▼                  │
│        ┌──────────┐     ┌──────────┐     ┌──────────┐              │
│        │developer │     │ operator │     │  viewer  │              │
│        │tool:*:*  │     │server:*  │     │ tool:*:  │              │
│        │          │     │          │     │   list   │              │
│        └──────────┘     └──────────┘     └──────────┘              │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

### Configuration

```yaml
rbac:
  roles:
    # Full access
    - name: admin
      permissions:
        - resource: "*"
          actions: ["*"]

    # Can execute all tools
    - name: developer
      permissions:
        - resource: "tool:*"
          actions: ["list", "execute"]
        - resource: "resource:*"
          actions: ["list", "read"]
        - resource: "prompt:*"
          actions: ["list", "get"]

    # Can only use specific server
    - name: github-user
      permissions:
        - resource: "tool:github:*"
          actions: ["list", "execute"]
        - resource: "server:github"
          actions: ["access"]

    # Read-only access
    - name: viewer
      permissions:
        - resource: "tool:*"
          actions: ["list"]
        - resource: "resource:*"
          actions: ["list"]
```

### Permission Format

```
resource: "type:server:name"
actions: ["list", "execute", "read", "admin"]

Examples:
  "tool:*"              → All tools on all servers
  "tool:github:*"       → All tools on github server
  "tool:github:create_issue" → Specific tool
  "server:github"       → Access to github server
  "resource:file://*"   → All file resources
```

### Implementation

```rust
impl RbacEngine {
    pub fn check(&self, identity: &Identity, resource: &str, action: &str) -> bool {
        for role_name in &identity.roles {
            if let Some(role) = self.roles.get(role_name) {
                for perm in &role.permissions {
                    if self.matches_resource(&perm.resource, resource)
                        && self.matches_action(&perm.actions, action)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn can_execute_tool(&self, identity: &Identity, tool_name: &str) -> bool {
        let resource = format!("tool:{}", tool_name);
        self.check(identity, &resource, "execute")
    }
}
```

---

## Rate Limiting

### Configuration

```yaml
rate_limit:
  # Default limits for all users
  default:
    requests_per_minute: 60
    burst: 10

  # Per-role overrides
  roles:
    admin:
      requests_per_minute: 1000
      burst: 100
    developer:
      requests_per_minute: 120
      burst: 20
    viewer:
      requests_per_minute: 30
      burst: 5
```

### Algorithm

Token Bucket algorithm with configurable refill rate:

```
┌─────────────────────────────────────────────────────────────────────┐
│                      Token Bucket Algorithm                          │
│                                                                      │
│   Bucket Capacity: burst (e.g., 10 tokens)                          │
│   Refill Rate: requests_per_minute / 60 tokens/second               │
│                                                                      │
│   ┌─────────────────────────────────────────┐                       │
│   │  ● ● ● ● ● ● ● ○ ○ ○                    │  7/10 tokens          │
│   └─────────────────────────────────────────┘                       │
│                     ▲                                                │
│                     │ +1 token/second                                │
│                                                                      │
│   Request arrives:                                                   │
│   - If tokens > 0: Allow, remove 1 token                            │
│   - If tokens = 0: Reject with 429 Too Many Requests                │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

### Response Headers

```http
HTTP/1.1 429 Too Many Requests
X-RateLimit-Limit: 60
X-RateLimit-Remaining: 0
X-RateLimit-Reset: 1702483200
Retry-After: 45
```

### Implementation

```rust
pub struct RateLimiter {
    limits: HashMap<String, RateLimit>,
    buckets: DashMap<String, TokenBucket>,
}

impl RateLimiter {
    pub fn check(&self, subject: &str) -> bool {
        let bucket = self.buckets
            .entry(subject.to_string())
            .or_insert_with(|| TokenBucket::new(self.default_limit));
        
        bucket.try_acquire()
    }
}
```

---

## Audit Logging

### Event Types

| Event Type | Description | Logged Data |
|------------|-------------|-------------|
| `auth.success` | Successful authentication | subject, method, ip |
| `auth.failure` | Failed authentication | reason, ip |
| `tool.execute` | Tool execution | tool, args, result, duration |
| `tool.denied` | Tool access denied | tool, reason, policy |
| `rate.limited` | Rate limit exceeded | subject, limit |
| `session.created` | New session | subject, client_info |
| `session.destroyed` | Session ended | subject, reason |

### Log Format

```json
{
  "@timestamp": "2025-12-13T12:00:00.000Z",
  "event_id": "550e8400-e29b-41d4-a716-446655440000",
  "event_type": "tool.execute",
  "actor": {
    "subject": "developer@example.com",
    "roles": ["developer"],
    "ip": "192.168.1.100"
  },
  "action": "execute",
  "resource": "tool:github:create_issue",
  "outcome": "success",
  "duration_ms": 234,
  "request_id": "req_abc123",
  "metadata": {
    "tool_args": {"repo": "owner/repo", "title": "..."}
  }
}
```

### Configuration

```yaml
audit:
  enabled: true
  
  # Output destinations
  outputs:
    - type: file
      path: /var/log/colloid/audit.log
      rotation:
        max_size: 100MB
        max_files: 10
    
    - type: stdout
      format: json
    
    # Future: external systems
    # - type: elasticsearch
    #   url: https://es.example.com
    # - type: splunk
    #   url: https://splunk.example.com

  # What to log
  events:
    - auth.*
    - tool.*
    - rate.*
    - session.*
```

### Implementation

```rust
pub struct AuditLogger {
    sender: mpsc::Sender<AuditEvent>,
}

impl AuditLogger {
    pub fn log_tool_call(
        &self,
        identity: &Identity,
        tool_name: &str,
        outcome: AuditOutcome,
        duration: Duration,
    ) {
        let event = AuditEvent {
            timestamp: Utc::now(),
            event_id: Uuid::new_v4(),
            event_type: AuditEventType::ToolExecute,
            actor: AuditActor::from(identity),
            action: "execute".to_string(),
            resource: format!("tool:{}", tool_name),
            outcome,
            duration_ms: Some(duration.as_millis() as u64),
            ..Default::default()
        };
        
        let _ = self.sender.try_send(event);
    }
}
```

---

## Input Validation

### Validation Rules

| Field | Rule | Limit |
|-------|------|-------|
| Tool name | Regex pattern | `^[a-zA-Z][a-zA-Z0-9_:-]*$` |
| Tool name length | Min/Max | 3-256 characters |
| JSON depth | Maximum nesting | 10 levels |
| Request body | Maximum size | 1 MB |
| Arguments | Maximum size | 1 MB |

### Configuration

```yaml
validation:
  tool_name:
    pattern: "^[a-zA-Z][a-zA-Z0-9_:-]*$"
    min_length: 3
    max_length: 256
  
  json:
    max_depth: 10
    max_size: 1048576  # 1MB
  
  request:
    max_body_size: 1048576  # 1MB
```

### Implementation

```rust
pub struct InputValidator {
    tool_name_regex: Regex,
    max_json_depth: usize,
    max_size: usize,
}

impl InputValidator {
    pub fn validate_call_tool(&self, name: &str, args: &Option<Value>) -> Result<()> {
        // Validate tool name format
        if !self.tool_name_regex.is_match(name) {
            return Err(ValidationError::InvalidToolName(name.to_string()));
        }
        
        // Validate tool name length
        if name.len() < 3 || name.len() > 256 {
            return Err(ValidationError::ToolNameLength);
        }
        
        // Validate arguments
        if let Some(args) = args {
            self.validate_json_depth(args, 0)?;
            self.validate_json_size(args)?;
        }
        
        Ok(())
    }
    
    fn validate_json_depth(&self, value: &Value, depth: usize) -> Result<()> {
        if depth > self.max_json_depth {
            return Err(ValidationError::JsonTooDeep);
        }
        
        match value {
            Value::Object(map) => {
                for v in map.values() {
                    self.validate_json_depth(v, depth + 1)?;
                }
            }
            Value::Array(arr) => {
                for v in arr {
                    self.validate_json_depth(v, depth + 1)?;
                }
            }
            _ => {}
        }
        
        Ok(())
    }
}
```

---

## Security Headers

All responses include security headers:

```http
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
X-XSS-Protection: 1; mode=block
Content-Security-Policy: default-src 'none'; frame-ancestors 'none'
Referrer-Policy: strict-origin-when-cross-origin
Cache-Control: no-store
X-Permitted-Cross-Domain-Policies: none
```

### Implementation

```rust
pub async fn security_headers_middleware(
    request: Request,
    next: Next,
) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    
    headers.insert("X-Content-Type-Options", "nosniff".parse().unwrap());
    headers.insert("X-Frame-Options", "DENY".parse().unwrap());
    headers.insert("X-XSS-Protection", "1; mode=block".parse().unwrap());
    headers.insert("Content-Security-Policy", 
        "default-src 'none'; frame-ancestors 'none'".parse().unwrap());
    headers.insert("Cache-Control", "no-store".parse().unwrap());
    
    response
}
```

---

## SSRF Protection

Remote runtime validates URLs to prevent Server-Side Request Forgery:

### Blocked Addresses

```
Private Networks:
  ❌ 10.0.0.0/8
  ❌ 172.16.0.0/12
  ❌ 192.168.0.0/16

Localhost:
  ❌ 127.0.0.0/8
  ❌ ::1

Link-Local:
  ❌ 169.254.0.0/16
  ❌ fe80::/10

Cloud Metadata:
  ❌ 169.254.169.254 (AWS, GCP, Azure)
  ❌ metadata.google.internal

Unspecified:
  ❌ 0.0.0.0/8
```

### Implementation

```rust
fn is_private_ip(host: &str) -> bool {
    if let Ok(ip) = host.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(ipv4) => {
                ipv4.is_private()
                    || ipv4.is_loopback()
                    || ipv4.is_link_local()
                    || ipv4.is_unspecified()
                    || ipv4.octets()[0] == 169 && ipv4.octets()[1] == 254
            }
            IpAddr::V6(ipv6) => {
                ipv6.is_loopback() || ipv6.is_unspecified()
            }
        }
    } else {
        // Block known metadata hostnames
        host == "metadata.google.internal"
            || host.ends_with(".internal")
    }
}
```

---

## Security Checklist

### Deployment

- [ ] TLS enabled for all connections
- [ ] API keys are at least 32 characters
- [ ] API keys are stored securely (not in code)
- [ ] Rate limiting is configured
- [ ] Audit logging is enabled
- [ ] Security headers are present

### Configuration

- [ ] No default/example API keys in production
- [ ] RBAC roles follow least-privilege principle
- [ ] Container runtime used for untrusted servers
- [ ] Network isolation enabled where appropriate

### Monitoring

- [ ] Audit logs are being collected
- [ ] Failed authentication alerts configured
- [ ] Rate limit alerts configured
- [ ] Anomaly detection for tool usage

---

## See Also

- [Configuration Guide](CONFIGURATION.md) - Full configuration reference
- [Runtimes Guide](RUNTIMES.md) - Container isolation details
- [API Reference](API.md) - Authentication in API calls
- [Security Skill](../.claude/skills/security.md) - Implementation details
