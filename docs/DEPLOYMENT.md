# Deployment Guide

Production deployment documentation for Colloid MCP Gateway.

## Deployment Options

| Option | Complexity | Isolation | Scalability | Use Case |
|--------|------------|-----------|-------------|----------|
| [Binary](#binary) | Simple | None | Single | Development |
| [Docker](#docker) | Simple | Container | Single | Small production |
| [Docker Compose](#docker-compose) | Medium | Container | Single | Medium production |
| [Kubernetes](#kubernetes) | Complex | Pod | Horizontal | Enterprise |

---

## Binary

Direct binary deployment for development or simple setups.

### Build

```bash
# Clone repository
git clone https://github.com/your-org/colloid.git
cd colloid

# Build release binary
cargo build --release

# Binary location
./target/release/colloid
```

### Run

```bash
# With config file
./colloid --config config.yaml

# With environment variables
RUST_LOG=colloid=info ./colloid --config config.yaml
```

### Systemd Service

```ini
# /etc/systemd/system/colloid.service
[Unit]
Description=Colloid MCP Gateway
After=network.target

[Service]
Type=simple
User=colloid
Group=colloid
WorkingDirectory=/opt/colloid
ExecStart=/opt/colloid/colloid --config /etc/colloid/config.yaml
Restart=always
RestartSec=5
Environment=RUST_LOG=colloid=info

[Install]
WantedBy=multi-user.target
```

```bash
# Enable and start
sudo systemctl enable colloid
sudo systemctl start colloid
sudo systemctl status colloid
```

---

## Docker

### Dockerfile

```dockerfile
# Build stage
FROM rust:1.75-slim AS builder

WORKDIR /app
RUN apt-get update && apt-get install -y pkg-config libssl-dev

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release

# Runtime stage
FROM node:20-slim

WORKDIR /app

# Install common MCP servers globally
RUN npm install -g \
    @modelcontextprotocol/server-github \
    @modelcontextprotocol/server-filesystem \
    @modelcontextprotocol/server-slack

# Copy binary
COPY --from=builder /app/target/release/colloid /usr/local/bin/

# Create non-root user
RUN useradd -r -s /bin/false colloid
USER colloid

EXPOSE 3001

HEALTHCHECK --interval=30s --timeout=10s --retries=3 \
    CMD curl -f http://localhost:3001/health || exit 1

CMD ["colloid", "--config", "/app/config.yaml"]
```

### Build and Run

```bash
# Build image
docker build -t colloid:latest .

# Run container
docker run -d \
  --name colloid \
  -p 3001:3001 \
  -e GITHUB_TOKEN=ghp_xxx \
  -v $(pwd)/config.yaml:/app/config.yaml:ro \
  colloid:latest

# View logs
docker logs -f colloid

# Health check
curl http://localhost:3001/health
```

### Docker Config

```yaml
# config.yaml for Docker
server:
  host: "0.0.0.0"
  port: 3001

auth:
  api_keys:
    - key: "${API_KEY}"
      subject: "admin"
      roles: [admin]

servers:
  - id: github
    command: mcp-server-github  # Globally installed
    args: []
    env:
      GITHUB_TOKEN: "${GITHUB_TOKEN}"
```

---

## Docker Compose

### docker-compose.yaml

```yaml
version: '3.8'

services:
  colloid:
    build: .
    container_name: colloid
    ports:
      - "3001:3001"
    environment:
      - RUST_LOG=colloid=info
      - API_KEY=${API_KEY}
      - GITHUB_TOKEN=${GITHUB_TOKEN}
      - SLACK_TOKEN=${SLACK_TOKEN}
    volumes:
      - ./config.yaml:/app/config.yaml:ro
      - colloid-logs:/var/log/colloid
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:3001/health"]
      interval: 30s
      timeout: 10s
      retries: 3
      start_period: 10s
    restart: unless-stopped
    networks:
      - colloid-network

  # Optional: Prometheus for metrics
  prometheus:
    image: prom/prometheus:latest
    ports:
      - "9090:9090"
    volumes:
      - ./prometheus.yml:/etc/prometheus/prometheus.yml:ro
    networks:
      - colloid-network

  # Optional: Grafana for dashboards
  grafana:
    image: grafana/grafana:latest
    ports:
      - "3000:3000"
    environment:
      - GF_SECURITY_ADMIN_PASSWORD=admin
    volumes:
      - grafana-data:/var/lib/grafana
    networks:
      - colloid-network

volumes:
  colloid-logs:
  grafana-data:

networks:
  colloid-network:
    driver: bridge
```

### .env File

```bash
# .env
API_KEY=your-secure-api-key-at-least-32-characters
GITHUB_TOKEN=ghp_xxxxxxxxxxxxxxxxxxxx
SLACK_TOKEN=xoxb-xxxxxxxxxxxxxxxxxxxx
```

### Run

```bash
# Start all services
docker-compose up -d

# View logs
docker-compose logs -f colloid

# Stop
docker-compose down
```

---

## Kubernetes

### Basic Deployment

```yaml
# k8s/namespace.yaml
apiVersion: v1
kind: Namespace
metadata:
  name: colloid
---
# k8s/secret.yaml
apiVersion: v1
kind: Secret
metadata:
  name: colloid-secrets
  namespace: colloid
type: Opaque
stringData:
  api-key: "your-secure-api-key-at-least-32-characters"
  github-token: "ghp_xxxxxxxxxxxxxxxxxxxx"
---
# k8s/configmap.yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: colloid-config
  namespace: colloid
data:
  config.yaml: |
    server:
      host: "0.0.0.0"
      port: 3001
    
    auth:
      api_keys:
        - key: "${API_KEY}"
          subject: "admin"
          roles: [admin]
    
    servers:
      - id: github
        command: mcp-server-github
        args: []
        env:
          GITHUB_TOKEN: "${GITHUB_TOKEN}"
---
# k8s/deployment.yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: colloid
  namespace: colloid
spec:
  replicas: 2
  selector:
    matchLabels:
      app: colloid
  template:
    metadata:
      labels:
        app: colloid
    spec:
      containers:
      - name: colloid
        image: your-registry/colloid:latest
        ports:
        - containerPort: 3001
          name: http
        env:
        - name: RUST_LOG
          value: "colloid=info"
        - name: API_KEY
          valueFrom:
            secretKeyRef:
              name: colloid-secrets
              key: api-key
        - name: GITHUB_TOKEN
          valueFrom:
            secretKeyRef:
              name: colloid-secrets
              key: github-token
        volumeMounts:
        - name: config
          mountPath: /app/config.yaml
          subPath: config.yaml
          readOnly: true
        resources:
          requests:
            memory: "256Mi"
            cpu: "250m"
          limits:
            memory: "512Mi"
            cpu: "500m"
        livenessProbe:
          httpGet:
            path: /health
            port: 3001
          initialDelaySeconds: 10
          periodSeconds: 30
        readinessProbe:
          httpGet:
            path: /health
            port: 3001
          initialDelaySeconds: 5
          periodSeconds: 10
      volumes:
      - name: config
        configMap:
          name: colloid-config
---
# k8s/service.yaml
apiVersion: v1
kind: Service
metadata:
  name: colloid
  namespace: colloid
spec:
  selector:
    app: colloid
  ports:
  - port: 80
    targetPort: 3001
    name: http
  type: ClusterIP
---
# k8s/ingress.yaml
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: colloid
  namespace: colloid
  annotations:
    nginx.ingress.kubernetes.io/ssl-redirect: "true"
spec:
  ingressClassName: nginx
  tls:
  - hosts:
    - mcp.example.com
    secretName: colloid-tls
  rules:
  - host: mcp.example.com
    http:
      paths:
      - path: /
        pathType: Prefix
        backend:
          service:
            name: colloid
            port:
              number: 80
```

### Deploy

```bash
# Apply all manifests
kubectl apply -f k8s/

# Check status
kubectl -n colloid get pods
kubectl -n colloid get svc
kubectl -n colloid get ingress

# View logs
kubectl -n colloid logs -f deployment/colloid

# Scale
kubectl -n colloid scale deployment/colloid --replicas=3
```

### Horizontal Pod Autoscaler

```yaml
# k8s/hpa.yaml
apiVersion: autoscaling/v2
kind: HorizontalPodAutoscaler
metadata:
  name: colloid
  namespace: colloid
spec:
  scaleTargetRef:
    apiVersion: apps/v1
    kind: Deployment
    name: colloid
  minReplicas: 2
  maxReplicas: 10
  metrics:
  - type: Resource
    resource:
      name: cpu
      target:
        type: Utilization
        averageUtilization: 70
  - type: Resource
    resource:
      name: memory
      target:
        type: Utilization
        averageUtilization: 80
```

---

## Production Checklist

### Security

- [ ] TLS enabled (HTTPS)
- [ ] API keys are secure (32+ chars)
- [ ] API keys stored in secrets manager
- [ ] RBAC configured with least privilege
- [ ] Rate limiting enabled
- [ ] Audit logging enabled
- [ ] Container runtime for untrusted servers

### Reliability

- [ ] Health checks configured
- [ ] Liveness/readiness probes
- [ ] Circuit breakers enabled
- [ ] Retry policies configured
- [ ] Graceful shutdown handling

### Observability

- [ ] Structured logging enabled
- [ ] Metrics exported (Prometheus)
- [ ] Traces exported (OpenTelemetry)
- [ ] Dashboards configured (Grafana)
- [ ] Alerts configured

### Performance

- [ ] Resource limits set
- [ ] Horizontal scaling configured
- [ ] Connection pooling enabled
- [ ] Caching configured

---

## Monitoring

### Prometheus Config

```yaml
# prometheus.yml
global:
  scrape_interval: 15s

scrape_configs:
  - job_name: 'colloid'
    static_configs:
      - targets: ['colloid:3001']
    metrics_path: /metrics
```

### Key Metrics

| Metric | Description |
|--------|-------------|
| `colloid_requests_total` | Total requests |
| `colloid_request_duration_seconds` | Request latency |
| `colloid_tool_calls_total` | Tool executions |
| `colloid_active_sessions` | Active sessions |
| `colloid_server_health` | Server health status |

### Grafana Dashboard

Import dashboard ID or use JSON:

```json
{
  "title": "Colloid MCP Gateway",
  "panels": [
    {
      "title": "Request Rate",
      "targets": [{"expr": "rate(colloid_requests_total[5m])"}]
    },
    {
      "title": "Error Rate",
      "targets": [{"expr": "rate(colloid_requests_total{status='error'}[5m])"}]
    },
    {
      "title": "P95 Latency",
      "targets": [{"expr": "histogram_quantile(0.95, rate(colloid_request_duration_seconds_bucket[5m]))"}]
    }
  ]
}
```

---

## Troubleshooting

### Common Issues

**Gateway won't start:**
```bash
# Check config syntax
colloid --config config.yaml --validate

# Check logs
RUST_LOG=colloid=debug colloid --config config.yaml
```

**MCP server not responding:**
```bash
# Check server status
curl http://localhost:3001/servers

# Check server logs
docker logs colloid 2>&1 | grep "server_id=github"
```

**Authentication failing:**
```bash
# Verify API key length (must be 32+ chars)
echo -n "your-api-key" | wc -c

# Test authentication
curl -v http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
```

**Rate limiting:**
```bash
# Check rate limit headers
curl -v http://localhost:3001/mcp \
  -H "X-API-Key: your-api-key" \
  -d '...' 2>&1 | grep "X-RateLimit"
```

---

## See Also

- [Configuration Guide](CONFIGURATION.md) - Configuration reference
- [Security Guide](SECURITY.md) - Security best practices
- [API Reference](API.md) - API documentation
