# Local Rust ranking benchmark

Run the reproducible 10,000-profile benchmark from the repository root:

```sh
cargo test --manifest-path backend/Cargo.toml --lib benchmark_ranking_path_10k_profiles -- --ignored --nocapture
```

The ignored unit benchmark generates the same deterministic synthetic pool on each run, creates local demo-hash embeddings, and exercises the production hard-filter evaluator and production hybrid scoring/ranking function. It uses no database, provider credentials, network access, or external service. The 10,000 profiles are intentionally passed directly to the ranking stage; the normal local retrieval entry point retains its existing 5,000-candidate guard.

The timer covers production scoring, hybrid chunk scoring, sorting, and top-12 selection. It excludes synthetic-data/embedding setup and input cloning. The report includes p50, p95, p99, and mean latency over 30 measured iterations after 3 warmups. Override the iteration counts when needed:

```sh
RANKING_BENCH_WARMUPS=5 RANKING_BENCH_ITERATIONS=50 \
  cargo test --manifest-path backend/Cargo.toml --lib benchmark_ranking_path_10k_profiles -- --ignored --nocapture
```

RSS is sampled between iterations (`/proc/self/status` on Linux, `ps` on macOS), so it is an approximate process-resident-memory reading, not an allocator measurement or guaranteed peak. It reports unavailable on other platforms. Results are hardware/compiler dependent; compare runs on the same host and build configuration. This benchmark does not include embedding-provider latency, database retrieval, or asynchronous explanation.
