# Build Command

Build the Colloid project.

## Instructions

Run the build process for Colloid:

1. First, check for any syntax errors:
```bash
cargo check
```

2. Run the full build:
```bash
cargo build
```

3. Build specific crate:
```bash
# Core library (protocol, transport, session)
cargo build -p colloid-core

# Server library (registry, runtime, health)
cargo build -p colloid-server

# Admin library (auth, RBAC, audit, metrics)
cargo build -p colloid-admin

# Main binary
cargo build -p colloid
```

4. If the user wants a release build:
```bash
cargo build --release
```

5. Report any compilation errors and suggest fixes.

6. After successful build, run `cargo clippy` to check for lints:
```bash
cargo clippy -- -D warnings
```

## Build Artifacts

```
target/
├── debug/
│   └── colloid          # Debug binary
└── release/
    └── colloid          # Release binary (optimized)
```

## Crate Structure

```
crates/
├── colloid/             # Main binary (HTTP server, handlers)
├── colloid-core/        # Protocol, transport, session, router
├── colloid-server/      # Registry, runtime (process/remote), health
└── colloid-admin/       # Auth, RBAC, audit, metrics
```

Report the build status and any warnings or errors found.
