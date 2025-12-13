# Code Review Command

Perform a code review on recent changes or specified files.

## Instructions

Review code for: $ARGUMENTS

Perform a comprehensive code review covering:

### 1. Rust Best Practices
- Proper error handling (Result, Option usage)
- Memory safety (no unnecessary clones, proper lifetimes)
- Async patterns (proper await usage, no blocking in async)
- Idiomatic Rust (iterators, pattern matching, type inference)

### 2. Security Review
- Input validation
- No hardcoded secrets
- Proper authentication/authorization checks (RBAC patterns)
- Safe deserialization of JSON-RPC messages
- Rate limiting applied correctly

### 3. Performance
- Unnecessary allocations
- Proper use of async/await
- DashMap for concurrent session/tool access
- Connection pooling for server connections

### 4. Architecture
- Follows 4-crate structure:
  - `colloid`: HTTP handlers, middleware, main entry
  - `colloid-core`: Protocol types, transport, session, router
  - `colloid-server`: Registry, runtime (process/remote), health
  - `colloid-admin`: Auth, RBAC, audit, metrics
- Proper separation of concerns
- Error types properly defined per crate

### 5. MCP Protocol Compliance
- Correct JSON-RPC 2.0 message handling
- Tool namespacing: `server_id:tool_name`
- Capability aggregation from multiple servers
- Session lifecycle management

### 6. Testing
- Test coverage for new code
- Edge cases considered
- Integration tests for critical paths

### 7. Documentation
- Public API documented
- Complex logic explained
- Examples provided where helpful

Format the review as:
```
## Summary
[Brief overview of changes]

## Issues Found
### Critical
- [issue]: [file:line] - [description]

### Warnings
- [issue]: [file:line] - [description]

### Suggestions
- [suggestion]: [file:line] - [description]

## Positive Observations
- [what's done well]

## Recommended Actions
1. [action item]
2. [action item]
```

Be constructive and specific with all feedback.
