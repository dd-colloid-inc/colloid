# Security Skill

Expert knowledge for implementing security in Colloid.

> Related: [ARCHITECTURE.md](../../ARCHITECTURE.md#security-architecture) | [CLAUDE.md](../../CLAUDE.md#oauth-21-authentication) | [INDEX.md](../../INDEX.md)

## Authentication

### API Key Authentication
```rust
// colloid-admin/src/auth/api_key.rs

use argon2::{Argon2, PasswordHash, PasswordVerifier};
use constant_time_eq::constant_time_eq;

pub struct ApiKeyAuth {
    /// Map of key_id (first 8 chars) -> hashed key
    keys: HashMap<String, StoredKey>,
}

struct StoredKey {
    hash: String,
    identity: Identity,
    expires_at: Option<DateTime<Utc>>,
}

impl ApiKeyAuth {
    pub fn validate(&self, key: &str) -> Result<Identity, AuthError> {
        // Key format: "mcp_xxxxxxxx_yyyyyyyy..."
        // key_id = "xxxxxxxx"
        if key.len() < 12 || !key.starts_with("mcp_") {
            return Err(AuthError::InvalidKeyFormat);
        }

        let key_id = &key[4..12];

        let stored = self.keys
            .get(key_id)
            .ok_or(AuthError::InvalidKey)?;

        // Check expiration
        if let Some(exp) = stored.expires_at {
            if Utc::now() > exp {
                return Err(AuthError::KeyExpired);
            }
        }

        // Verify with constant-time comparison
        let parsed_hash = PasswordHash::new(&stored.hash)
            .map_err(|_| AuthError::InvalidKey)?;

        Argon2::default()
            .verify_password(key.as_bytes(), &parsed_hash)
            .map_err(|_| AuthError::InvalidKey)?;

        Ok(stored.identity.clone())
    }
}
```

### JWT Validation
```rust
// colloid-admin/src/auth/jwt.rs

use jsonwebtoken::{decode, DecodingKey, Validation, Algorithm};

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    pub iss: String,
    pub aud: Vec<String>,
    #[serde(default)]
    pub roles: Vec<String>,
}

pub struct JwtValidator {
    decoding_key: DecodingKey,
    validation: Validation,
}

impl JwtValidator {
    pub fn new(config: &JwtConfig) -> Result<Self> {
        let decoding_key = match &config.key_source {
            KeySource::Secret(secret) => DecodingKey::from_secret(secret.as_bytes()),
            KeySource::RsaPublicKey(pem) => DecodingKey::from_rsa_pem(pem.as_bytes())?,
            KeySource::Jwks(url) => {
                // Fetch JWKS from URL
                todo!("Implement JWKS fetching")
            }
        };

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[&config.issuer]);
        validation.set_audience(&config.audience);

        Ok(Self { decoding_key, validation })
    }

    pub fn validate(&self, token: &str) -> Result<Identity, AuthError> {
        let token_data = decode::<Claims>(token, &self.decoding_key, &self.validation)
            .map_err(|e| AuthError::JwtInvalid(e.to_string()))?;

        Ok(Identity {
            subject: token_data.claims.sub,
            roles: token_data.claims.roles,
            ..Default::default()
        })
    }
}
```

### OIDC Authentication
```rust
// colloid-admin/src/auth/oidc.rs

use openidconnect::{
    core::{CoreClient, CoreProviderMetadata, CoreIdTokenClaims},
    reqwest::async_http_client,
    IssuerUrl, ClientId, ClientSecret,
};

pub struct OidcProvider {
    client: CoreClient,
}

impl OidcProvider {
    pub async fn new(config: &OidcConfig) -> Result<Self> {
        let issuer = IssuerUrl::new(config.issuer.clone())?;

        // Discover provider metadata
        let metadata = CoreProviderMetadata::discover_async(issuer, async_http_client)
            .await?;

        let client = CoreClient::from_provider_metadata(
            metadata,
            ClientId::new(config.client_id.clone()),
            config.client_secret.as_ref().map(|s| ClientSecret::new(s.clone())),
        );

        Ok(Self { client })
    }

    pub async fn validate_token(&self, token: &str) -> Result<Identity, AuthError> {
        // Validate ID token
        let verifier = self.client.id_token_verifier();

        // Parse and verify
        let id_token = openidconnect::IdToken::from_str(token)?;
        let claims: &CoreIdTokenClaims = id_token.claims(&verifier, |_| Ok(()))?;

        Ok(Identity {
            subject: claims.subject().to_string(),
            roles: claims
                .additional_claims()
                .get("roles")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            ..Default::default()
        })
    }
}
```

### Auth Middleware
```rust
// colloid/src/middleware/auth.rs

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};

pub async fn auth_middleware(
    State(auth): State<Arc<AuthService>>,
    mut request: Request,
    next: Next,
) -> Result<Response, AuthError> {
    // Try Bearer token first
    let identity = if let Some(auth_header) = request.headers().get("Authorization") {
        let auth_str = auth_header.to_str().map_err(|_| AuthError::InvalidHeader)?;

        if let Some(token) = auth_str.strip_prefix("Bearer ") {
            auth.validate_jwt(token).await?
        } else {
            return Err(AuthError::InvalidHeader);
        }
    }
    // Try API key header
    else if let Some(api_key) = request.headers().get("X-API-Key") {
        let key = api_key.to_str().map_err(|_| AuthError::InvalidHeader)?;
        auth.validate_api_key(key)?
    }
    else {
        return Err(AuthError::MissingCredentials);
    };

    // Store identity in request extensions
    request.extensions_mut().insert(identity);

    Ok(next.run(request).await)
}
```

## Authorization (RBAC)

### Role & Permission Model
```rust
// colloid-admin/src/rbac/mod.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Role {
    pub name: String,
    pub permissions: Vec<Permission>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Permission {
    /// Resource pattern: "tool:*", "tool:github:*", "resource:file://*"
    pub resource: String,
    /// Actions: "list", "execute", "read", "admin"
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Identity {
    pub subject: String,
    pub roles: Vec<String>,
    pub attributes: HashMap<String, String>,
}
```

### RBAC Engine
```rust
// colloid-admin/src/rbac/engine.rs

pub struct RbacEngine {
    roles: HashMap<String, Role>,
}

impl RbacEngine {
    pub fn new(roles: Vec<Role>) -> Self {
        let roles = roles.into_iter().map(|r| (r.name.clone(), r)).collect();
        Self { roles }
    }

    /// Check if identity can perform action on resource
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

    fn matches_resource(&self, pattern: &str, resource: &str) -> bool {
        if pattern == "*" {
            return true;
        }

        if pattern.ends_with('*') {
            let prefix = &pattern[..pattern.len() - 1];
            return resource.starts_with(prefix);
        }

        pattern == resource
    }

    fn matches_action(&self, allowed: &[String], action: &str) -> bool {
        allowed.contains(&"*".to_string()) || allowed.contains(&action.to_string())
    }
}

impl RbacEngine {
    /// Check tool access: "tool:github:create_issue"
    pub fn can_execute_tool(&self, identity: &Identity, tool_name: &str) -> bool {
        let resource = format!("tool:{}", tool_name);
        self.check(identity, &resource, "execute")
    }

    /// Check resource access: "resource:file:///workspace/foo.txt"
    pub fn can_read_resource(&self, identity: &Identity, uri: &str) -> bool {
        let resource = format!("resource:{}", uri);
        self.check(identity, &resource, "read")
    }

    /// Check server access
    pub fn can_access_server(&self, identity: &Identity, server_id: &str) -> bool {
        let resource = format!("server:{}", server_id);
        self.check(identity, &resource, "access")
    }
}
```

### Example RBAC Configuration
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
          actions: ["list", "execute"]
        - resource: "resource:*"
          actions: ["list", "read"]
        - resource: "server:*"
          actions: ["access"]

    - name: readonly
      permissions:
        - resource: "tool:*"
          actions: ["list"]
        - resource: "resource:*"
          actions: ["list", "read"]

    - name: github-only
      permissions:
        - resource: "tool:github:*"
          actions: ["list", "execute"]
        - resource: "server:github"
          actions: ["access"]
```

## Rate Limiting

### Token Bucket Implementation
```rust
// colloid-admin/src/ratelimit/limiter.rs

use governor::{Quota, RateLimiter, state::keyed::DefaultKeyedStateStore};
use nonzero_ext::nonzero;

pub struct RateLimitService {
    /// Per-user rate limiter
    user_limiter: RateLimiter<String, DefaultKeyedStateStore<String>, DefaultClock>,
    /// Global rate limiter
    global_limiter: RateLimiter<(), DefaultKeyedStateStore<()>, DefaultClock>,
}

impl RateLimitService {
    pub fn new(config: &RateLimitConfig) -> Self {
        let user_quota = Quota::per_minute(nonzero!(config.per_user.requests_per_minute))
            .allow_burst(nonzero!(config.per_user.burst));

        let global_quota = Quota::per_minute(nonzero!(config.default.requests_per_minute))
            .allow_burst(nonzero!(config.default.burst));

        Self {
            user_limiter: RateLimiter::keyed(user_quota),
            global_limiter: RateLimiter::keyed(global_quota),
        }
    }

    pub fn check(&self, identity: &Identity) -> Result<(), RateLimitError> {
        // Check global limit
        self.global_limiter
            .check_key(&())
            .map_err(|_| RateLimitError::GlobalLimitExceeded)?;

        // Check per-user limit
        self.user_limiter
            .check_key(&identity.subject)
            .map_err(|_| RateLimitError::UserLimitExceeded)?;

        Ok(())
    }
}
```

### Rate Limit Middleware
```rust
pub async fn rate_limit_middleware(
    State(limiter): State<Arc<RateLimitService>>,
    request: Request,
    next: Next,
) -> Result<Response, RateLimitError> {
    let identity = request.extensions()
        .get::<Identity>()
        .ok_or(RateLimitError::NoIdentity)?;

    limiter.check(identity)?;

    Ok(next.run(request).await)
}
```

## Audit Logging

### Audit Event Types
```rust
// colloid-admin/src/audit/event.rs

#[derive(Debug, Serialize)]
pub struct AuditEvent {
    #[serde(rename = "@timestamp")]
    pub timestamp: DateTime<Utc>,
    pub event_id: Uuid,
    pub event_type: AuditEventType,

    // Who
    pub actor: AuditActor,

    // What
    pub action: String,
    pub resource: String,

    // Result
    pub outcome: AuditOutcome,

    // Context
    pub request_id: String,
    pub session_id: Option<String>,
    pub client_ip: Option<IpAddr>,
    pub metadata: HashMap<String, Value>,
}

#[derive(Debug, Serialize)]
pub struct AuditActor {
    pub subject: String,
    pub roles: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditEventType {
    Authentication,
    Authorization,
    ToolCall,
    ResourceAccess,
    SessionCreated,
    SessionDestroyed,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutcome {
    Success,
    Failure { reason: String },
    Denied { policy: String },
}
```

### Audit Logger
```rust
// colloid-admin/src/audit/logger.rs

pub struct AuditLogger {
    sender: mpsc::Sender<AuditEvent>,
}

impl AuditLogger {
    pub fn new(sink: Box<dyn AuditSink>) -> Self {
        let (sender, receiver) = mpsc::channel(10000);

        // Background writer task
        tokio::spawn(Self::writer_task(receiver, sink));

        Self { sender }
    }

    async fn writer_task(
        mut receiver: mpsc::Receiver<AuditEvent>,
        sink: Box<dyn AuditSink>,
    ) {
        let mut batch = Vec::with_capacity(100);
        let mut interval = tokio::time::interval(Duration::from_secs(1));

        loop {
            tokio::select! {
                Some(event) = receiver.recv() => {
                    batch.push(event);
                    if batch.len() >= 100 {
                        if let Err(e) = sink.write_batch(&batch).await {
                            eprintln!("Audit write failed: {}", e);
                        }
                        batch.clear();
                    }
                }
                _ = interval.tick() => {
                    if !batch.is_empty() {
                        if let Err(e) = sink.write_batch(&batch).await {
                            eprintln!("Audit write failed: {}", e);
                        }
                        batch.clear();
                    }
                }
            }
        }
    }

    pub fn log(&self, event: AuditEvent) {
        if let Err(e) = self.sender.try_send(event) {
            eprintln!("Audit channel full: {}", e);
        }
    }

    // Convenience methods
    pub fn log_tool_call(
        &self,
        identity: &Identity,
        tool_name: &str,
        outcome: AuditOutcome,
        request_id: &str,
    ) {
        self.log(AuditEvent {
            timestamp: Utc::now(),
            event_id: Uuid::new_v4(),
            event_type: AuditEventType::ToolCall,
            actor: AuditActor {
                subject: identity.subject.clone(),
                roles: identity.roles.clone(),
            },
            action: "execute".to_string(),
            resource: format!("tool:{}", tool_name),
            outcome,
            request_id: request_id.to_string(),
            session_id: None,
            client_ip: None,
            metadata: HashMap::new(),
        });
    }
}
```

### Audit Sink (File)
```rust
#[async_trait]
pub trait AuditSink: Send + Sync {
    async fn write_batch(&self, events: &[AuditEvent]) -> Result<()>;
}

pub struct FileAuditSink {
    file: Mutex<File>,
}

#[async_trait]
impl AuditSink for FileAuditSink {
    async fn write_batch(&self, events: &[AuditEvent]) -> Result<()> {
        let mut file = self.file.lock().await;

        for event in events {
            let json = serde_json::to_string(event)?;
            file.write_all(json.as_bytes()).await?;
            file.write_all(b"\n").await?;
        }

        file.sync_all().await?;
        Ok(())
    }
}
```

## Input Validation

```rust
use validator::Validate;

#[derive(Debug, Deserialize, Validate)]
pub struct CallToolParams {
    #[validate(length(min = 1, max = 256))]
    #[validate(regex(path = "TOOL_NAME_REGEX"))]
    pub name: String,

    #[validate(custom = "validate_arguments")]
    pub arguments: Option<Value>,
}

lazy_static! {
    static ref TOOL_NAME_REGEX: Regex = Regex::new(r"^[a-zA-Z][a-zA-Z0-9_:-]*$").unwrap();
}

fn validate_arguments(args: &Option<Value>) -> Result<(), ValidationError> {
    if let Some(value) = args {
        // Check JSON depth
        if json_depth(value) > 10 {
            return Err(ValidationError::new("too_deep"));
        }

        // Check size
        let size = serde_json::to_string(value)?.len();
        if size > 1_000_000 {
            return Err(ValidationError::new("too_large"));
        }
    }
    Ok(())
}
```

## Security Checklist

- [ ] TLS enabled for all connections
- [ ] JWT/OIDC tokens validated
- [ ] API keys hashed with Argon2
- [ ] RBAC enforced before tool execution
- [ ] Rate limiting enabled
- [ ] Audit logging for all actions
- [ ] Input validation on all params
- [ ] No secrets in logs
- [ ] Constant-time comparisons for secrets
