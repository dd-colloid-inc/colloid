# Documentation Command

Generate or update documentation for the Colloid project.

## Instructions

Generate documentation for: $ARGUMENTS

Available documentation tasks:

### 1. API Documentation
```bash
cargo doc --no-deps --open
```

### 2. Module Documentation
For a specific module, ensure it has:
- Module-level `//!` documentation
- Public item `///` documentation
- Examples in doc comments
- Links to related items

### 3. Architecture Documentation
Update ARCHITECTURE.md with:
- New components
- Changed data flows
- Updated diagrams

### 4. README Updates
Update README.md with:
- New features
- Changed configuration
- Updated examples

### 5. Changelog Entry
Add to CHANGELOG.md:
```markdown
## [Unreleased]

### Added
- New feature description

### Changed
- Changed behavior description

### Fixed
- Bug fix description
```

### Documentation Standards

```rust
/// Brief description of the item.
///
/// Longer description with more details about behavior,
/// use cases, and important notes.
///
/// # Arguments
///
/// * `param` - Description of parameter
///
/// # Returns
///
/// Description of return value
///
/// # Errors
///
/// * `ErrorType` - When this error occurs
///
/// # Examples
///
/// ```rust
/// let result = function(arg);
/// assert!(result.is_ok());
/// ```
///
/// # Panics
///
/// Describe panic conditions (if any)
pub fn function(param: Type) -> Result<Output> {
    // implementation
}
```

### Crate Documentation Structure

```
crates/
├── colloid/             # Main binary
│   └── src/lib.rs           # //! MCP Gateway HTTP server
├── colloid-core/        # Core library
│   └── src/lib.rs           # //! Protocol, transport, session, router
├── colloid-server/      # Server library
│   └── src/lib.rs           # //! Registry, runtime, health
└── colloid-admin/       # Admin library
    └── src/lib.rs           # //! Auth, RBAC, audit, metrics
```

Generate the requested documentation following these standards.
