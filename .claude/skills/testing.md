# Testing Skill

Testing patterns for Colloid. Use when writing unit tests, integration tests, or mocks.

> Related: [CLAUDE.md](../../CLAUDE.md)

## Quick Reference

| Test Type | Location | Command |
|-----------|----------|---------|
| Unit tests | Inline in `src/*.rs` | `cargo test` |
| Crate tests | `cargo test -p <crate>` | `cargo test -p colloid-core` |
| All tests | Workspace | `cargo test --workspace` |

## Test Structure

Tests are inline in each module:

```rust
// src/router/mod.rs

pub fn parse_tool_name(name: &str) -> Result<(&str, &str)> {
    // implementation
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_tool_name() {
        let (server, tool) = parse_tool_name("github:create_issue").unwrap();
        assert_eq!(server, "github");
        assert_eq!(tool, "create_issue");
    }

    #[test]
    fn test_invalid_tool_name() {
        assert!(parse_tool_name("invalid").is_err());
    }
}
```

## Async Tests

```rust
#[tokio::test]
async fn test_session_lifecycle() {
    let manager = SessionManager::new();
    let session = manager.create(Identity::default()).await.unwrap();
    assert!(manager.get(&session.id).await.is_some());
    manager.remove(&session.id).await;
    assert!(manager.get(&session.id).await.is_none());
}
```

## Test Patterns

### Error Cases
```rust
#[test]
fn test_error_case() {
    let result = function_that_fails();
    assert!(matches!(result, Err(CoreError::InvalidToolName(_))));
}
```

### Setup Helper
```rust
fn setup_test_rbac() -> RbacEngine {
    RbacEngine::new(vec![
        Role { name: "admin".into(), permissions: vec![/* ... */] },
    ])
}

#[test]
fn test_rbac() {
    let rbac = setup_test_rbac();
    // test...
}
```

### Timeout Test
```rust
#[tokio::test]
async fn test_timeout() {
    let result = tokio::time::timeout(
        Duration::from_millis(100),
        slow_operation(),
    ).await;
    assert!(result.is_err()); // Timed out
}
```

## Commands

```bash
# Run all tests
cargo test

# Run specific crate
cargo test -p colloid-core

# Run specific test
cargo test test_parse_tool_name

# Run with output
cargo test -- --nocapture

# Run ignored tests
cargo test -- --ignored
```

## Test Checklist

- [ ] Unit test for each public function
- [ ] Error cases covered
- [ ] Edge cases (empty input, max values)
- [ ] Async operations tested with `#[tokio::test]`
- [ ] No `unwrap()` in test setup (use `?` with `Result`)
