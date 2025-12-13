# Lint Command

Run linting and formatting checks on the Colloid project.

## Instructions

Execute linting and formatting tools:

1. Check formatting:
```bash
cargo fmt -- --check
```

2. If formatting issues found, fix them:
```bash
cargo fmt
```

3. Run Clippy lints:
```bash
cargo clippy -- -D warnings
```

4. Run Clippy on specific crate:
```bash
cargo clippy -p colloid-core -- -D warnings
cargo clippy -p colloid-server -- -D warnings
cargo clippy -p colloid-admin -- -D warnings
cargo clippy -p colloid -- -D warnings
```

5. Check for security vulnerabilities (if cargo-audit is installed):
```bash
cargo audit 2>/dev/null || echo "cargo-audit not installed, skipping security check"
```

6. Check for unused dependencies (if cargo-udeps is installed):
```bash
cargo +nightly udeps 2>/dev/null || echo "cargo-udeps not installed, skipping unused deps check"
```

7. Report:
   - Formatting issues found and fixed
   - Clippy warnings/errors with file locations
   - Security vulnerabilities if any
   - Suggestions for improvements

## Common Lint Issues

### Async Patterns
```rust
// Bad: blocking in async context
async fn bad() {
    std::thread::sleep(Duration::from_secs(1));
}

// Good: use tokio sleep
async fn good() {
    tokio::time::sleep(Duration::from_secs(1)).await;
}
```

### Error Handling
```rust
// Bad: unwrap in library code
let value = result.unwrap();

// Good: propagate error
let value = result?;
```

### Clone Usage
```rust
// Bad: unnecessary clone
let data = expensive_data.clone();
process(&data);

// Good: borrow when possible
process(&expensive_data);
```

Provide actionable feedback for each issue found.
