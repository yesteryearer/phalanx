# Benchmarks

The spec's throughput target for the native engine (section 11.5) is at least 250,000 random plies per second on one core. In each ply the engine counts the legal actions, takes one uniformly at random, applies it, picks targets at random, and resolves the combat. A new game starts whenever one ends. The benchmarks are in `crates/phalanx-core/benches/engine.rs`.

## 2026-09-26, commit 2068957

- **Machine:** Apple M2, macOS 26.5.2.
- **Build:** Rust 1.98.1, release profile. Criterion 0.8 ran without rayon, on one thread.
- **Command:** `nice -n 19 cargo bench -p phalanx-core --bench engine`. At the lowest priority macOS may run the benchmark on the efficiency cores, so these numbers are a floor.

| Benchmark | Median | 95% interval |
|---|---|---|
| Random play, 10,000 plies | 16.90 ms, **591,700 plies per second** | 16.88–16.93 ms |
| Legal actions at the start (78 actions) | 648 ns | 647–649 ns |
| Apply `g5-g6:NW` | 19.3 ns | 19.1–19.4 ns |
| Preview `g5-g6:NW` | 491 ns | 464–526 ns |
| Resolve the worked example | 358 ns | 353–364 ns |
| Print and parse a position | 910 ns | 901–924 ns |

Throughput is 2.4 times the target. A random ply takes about 1.7 µs. Legal-action generation runs twice per ply, once to count and once to pick, and accounts for about 1 µs of that; resolve accounts for most of the rest.
