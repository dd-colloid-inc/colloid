# Contributing to Colloid

Thank you for your interest in contributing to Colloid! This document provides guidelines for contributing to the project.

## Code of Conduct

By participating in this project, you agree to maintain a respectful and inclusive environment for everyone.

## Getting Started

### Prerequisites

- Rust 1.75 or later
- Docker (optional, for container runtime testing)

### Setting Up Development Environment

```bash
# Clone the repository
git clone https://github.com/dd-colloid-inc/colloid.git
cd colloid

# Build the project
cargo build

# Run tests
cargo test

# Run with example config
cargo run -p colloid -- --config examples/config.nba.yaml
```

## Development Workflow

### Before Making Changes

1. Create a new branch from `master`:
   ```bash
   git checkout -b feature/your-feature-name
   ```

2. Make sure the project builds and tests pass:
   ```bash
   cargo build
   cargo test
   ```

### Making Changes

1. Follow the existing code style and patterns
2. Write tests for new functionality
3. Update documentation as needed

### Code Quality Checks

Before submitting your changes, run all quality checks:

```bash
cargo fmt && cargo clippy -- -D warnings && cargo test && cargo check
```

All checks must pass before your PR can be merged.

### Commit Messages

Use clear, descriptive commit messages:

- `feat: add new inspection policy type`
- `fix: resolve race condition in session manager`
- `docs: update README with SSE examples`
- `refactor: simplify error handling in router`
- `test: add integration tests for container runtime`

## Pull Request Process

1. Ensure all tests pass locally
2. Update documentation if you've changed APIs
3. Fill out the pull request template
4. Request review from maintainers

### PR Requirements

- All CI checks must pass
- Code must be formatted with `cargo fmt`
- No Clippy warnings (with `-D warnings`)
- All tests must pass
- Documentation updated for API changes

## Project Structure

```
crates/
├── colloid/           # Main binary (HTTP server, handlers)
├── colloid-core/      # Protocol, transport, session, router
├── colloid-server/    # Registry, runtime, health, resilience
├── colloid-admin/     # Auth, RBAC, audit, metrics
└── colloid-operator/  # Kubernetes operator (optional)
```

## Adding New Features

### Adding a New Runtime Type

1. Implement the `Runtime` trait in `colloid-server/src/runtime/`
2. Add circuit breaker integration
3. Update config parsing
4. Write tests

### Adding a New Auth Provider

1. Implement in `colloid-admin/src/auth/`
2. Add to auth middleware
3. Write tests

### Adding a New Inspection Policy

1. Add matcher in `colloid-core/src/inspection/matcher.rs`
2. Add action in `colloid-core/src/inspection/actions.rs`
3. Update config parsing
4. Write tests

## Testing

### Running Tests

```bash
# Run all tests
cargo test

# Run tests with output
cargo test -- --nocapture

# Run specific test
cargo test test_name

# Run tests for a specific crate
cargo test -p colloid-core
```

### Integration Tests

Integration tests are located in `tests/` directory:

```bash
# Build test containers first
docker build -t mcp-echo-server:latest tests/mcp-echo-server/

# Run integration tests
cargo test --test '*'
```

## Documentation

- API documentation: `cargo doc --open`
- Architecture: [ARCHITECTURE.md](ARCHITECTURE.md)
- Developer guide: [CLAUDE.md](CLAUDE.md)

## Security

If you discover a security vulnerability, please report it responsibly:

1. Do NOT open a public issue
2. Email the maintainers directly
3. Provide details about the vulnerability
4. Allow time for a fix before public disclosure

## License

By contributing, you agree that your contributions will be licensed under the Apache License 2.0.

## Questions?

- Open a [GitHub Issue](https://github.com/dd-colloid-inc/colloid/issues)
- Check existing [Discussions](https://github.com/dd-colloid-inc/colloid/discussions)
