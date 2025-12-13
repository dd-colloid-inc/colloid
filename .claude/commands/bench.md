# Benchmark Command

Run performance benchmarks for Colloid.

## Instructions

Run benchmarks for: $ARGUMENTS

Execute performance benchmarks:

### 1. Run All Benchmarks
```bash
cargo bench
```

### 2. Run Specific Benchmark
```bash
cargo bench --bench {bench_name}
```

### 3. Generate Benchmark Report
```bash
cargo bench -- --save-baseline current
```

### 4. Compare Against Baseline
```bash
cargo bench -- --baseline previous
```

### Benchmark Categories

#### Protocol Benchmarks (colloid-core)
- JSON-RPC message parsing
- Message serialization/deserialization
- Tool name parsing (namespaced format)
- Request routing

#### Session Benchmarks (colloid-core)
- Session creation/lookup
- Concurrent session access (DashMap)
- Session cleanup

#### Server Benchmarks (colloid-server)
- Server spawn time (ProcessRuntime)
- Health check latency
- Tool aggregation from multiple servers

#### Admin Benchmarks (colloid-admin)
- Auth token validation (JWT, API key)
- RBAC permission checks
- Rate limit evaluation

### Creating New Benchmarks

Add to `benches/`:
```rust
use criterion::{criterion_group, criterion_main, Criterion};

fn benchmark_function(c: &mut Criterion) {
    c.bench_function("function_name", |b| {
        b.iter(|| {
            // Code to benchmark
        })
    });
}

criterion_group!(benches, benchmark_function);
criterion_main!(benches);
```

### Performance Analysis

After running benchmarks:
1. Review throughput (ops/sec)
2. Check latency distributions (p50, p95, p99)
3. Identify outliers
4. Compare against previous runs
5. Profile hotspots with flamegraph if needed

### Key Performance Targets

| Operation | Target |
|-----------|--------|
| JSON-RPC parse | < 10μs |
| Tool routing | < 1μs |
| Session lookup | < 1μs |
| Auth validation | < 100μs |
| RBAC check | < 10μs |

Report benchmark results with analysis and recommendations.
