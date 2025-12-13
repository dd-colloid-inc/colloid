# Build stage
FROM rust:1.85-slim-bookworm AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

# Copy manifests
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

# Build release binary
RUN cargo build --release --bin colloid

# Runtime stage
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -r -s /bin/false colloid

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/colloid /app/colloid

# Copy default config
COPY config.example.yaml /app/config.yaml

# Set ownership
RUN chown -R colloid:colloid /app

USER colloid

EXPOSE 3001

ENTRYPOINT ["/app/colloid"]
CMD ["--config", "/app/config.yaml"]
