# Test Command

Run tests for the Colloid project.

## Instructions

Execute the test suite for Colloid:

1. Run all tests:
```bash
cargo test
```

2. If the user specifies a crate, run tests for that crate:
```bash
# Core crate (protocol, transport, session)
cargo test -p colloid-core

# Server crate (registry, runtime, health)
cargo test -p colloid-server

# Admin crate (auth, RBAC, audit, metrics)
cargo test -p colloid-admin

# Main binary crate (handlers, middleware)
cargo test -p colloid
```

3. For integration tests:
```bash
cargo test --test '*'
```

4. Show test output for failures:
```bash
cargo test -- --nocapture
```

5. Run specific test by name:
```bash
cargo test test_tool_routing
```

6. Run tests with coverage (requires cargo-tarpaulin):
```bash
cargo tarpaulin --out Html
```

7. Report:
   - Number of tests passed/failed
   - Any failing test details
   - Suggestions for fixing failures

## Test Categories

### Unit Tests (inline in source)
```
crates/
├── colloid/src/          # Handler and middleware tests
├── colloid-core/src/     # Protocol, transport, session tests
├── colloid-server/src/   # Registry, runtime, health tests
└── colloid-admin/src/    # Auth, RBAC, audit tests
```

### Integration Tests
```
tests/
├── e2e/                      # End-to-end gateway tests
│   └── gateway_test.rs
└── fixtures/                 # Test data
    ├── config/
    └── servers/
```

If tests fail, analyze the error messages and suggest fixes.
