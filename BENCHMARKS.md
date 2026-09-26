# Benchmarks

The spec's throughput target for the native engine (section 11.5) is at least 250,000 random plies per second on one core. In each ply the engine counts the legal actions, takes one uniformly at random, applies it, picks targets at random, and resolves the combat. A new game starts whenever one ends. The benchmarks are in `crates/phalanx-core/benches/engine.rs`.

## Rules v2: 2026-09-26, commit 7e0c93c

- **Machine, build and command:** as for rules v1, below. Other applications were open (a load average of 3 when the run began). The random games start from v2's start, eleven a side.

| Benchmark | Median | 95% interval |
|---|---|---|
| Random play, 10,000 plies | 20.36 ms, **491,200 plies per second** | 20.05–20.83 ms |
| Legal actions at the start (103 actions) | 456 ns | 454–459 ns |
| Apply `g5-g6:NW` | 19.4 ns | 19.4–19.5 ns |
| Preview `g5-g6:NW` | 832 ns | 822–851 ns |
| Resolve the worked example | 562 ns | 558–566 ns |
| Print and parse a position | 874 ns | 873–876 ns |

Throughput is twice the target; a random ply takes about 2.0 µs. The commit before, e89da54, measured straight before under the same load, gave 283,900 plies per second (35.22 ms) and 1.20 µs for the start's legal actions: legal actions then checked a step's destination once for each of its four facings, by searching both armies. Commit 7e0c93c checks each direction once, against a bitset of occupied tiles. Preview and resolve do more work than under v1: each strike counts its striker's supporters, and each struck hoplite is tallied.

## Rules v1: 2026-09-26, commit 2068957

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

## Browser timings: 2026-09-26, commit 32306fb

Spec 11.5 has two browser targets, measured and recorded rather than asserted in CI: any authority call from the interface, worker messaging included, under 2 ms at the 99th percentile; and 60 frames per second during combat on a 2020-or-newer laptop.

- **Machine:** MacBook Air (Apple M2, Mac14,2), macOS 26.5.2.
- **Browsers:** the headless Chromium 153, Firefox 155 and WebKit 26.6 of Playwright 1.63, on the production build.
- **Command:** `cd web && npm run perf`, at `nice -n 19` and without Playwright's tracing, which holds up WebKit's frames.
- Firefox and WebKit give `performance.now()` in whole milliseconds here, so their figures are coarse.

### Authority calls

Four reference games, a1 to a4 (206 turns), played by tapping, with each call timed from its sending to its reply (`?perf=1`). Median and 99th percentile, in milliseconds:

| Call | Chromium | Firefox | WebKit |
|---|---|---|---|
| Every call | 13.9 and 17.6 (1,060 calls) | 1 and 4 (854 calls) | 1 and 4 (854 calls) |
| `legalActions` | 0.7 and 1.3 | 0 and 2 | 2 and 5 |
| `presentationDone` | 0.8 and 1.1 | 1 and 4 | 1 and 3 |
| `preview` | 15.4 and 17.9 | 1 and 3 | 1 and 2 |
| `submitAction` | 14.4 and 17.1 | 0 and 2 | 0 and 1 |
| `submitAssignment` | 15.2 and 18.1 | 0 and 1 | 0 and 4 |
| `newGame` (4 calls) | 16.3 and 24.2 | 1 and 11 | 2 and 20 |

The worker answers within a millisecond; what stretches Chromium's figures is when the page is handed the reply. After a tap or a click, Chromium puts off other work until it has painted the next frame, so a call sent from an input (`preview`, `submitAction`, `submitAssignment`, `newGame`) waits for that frame, 10 to 17 ms. A Chromium trace of one tap on a corner target shows it: the worker handled the request in 0.63 ms, and the page's main thread then sat idle until the frame at 16.2 ms, straight after which it took the reply. Calls sent from the presentation queue rather than from an input, `legalActions` and `presentationDone`, come back within 1.1 to 1.3 ms at the 99th percentile. Spec 11.5 (v1.3, the owner's call) counts the authority and its messaging and leaves that wait out, so the 2 ms target holds; end to end, Chromium adds up to a frame to calls made from an input, whatever the authority does.

Chromium asks for each tapped move's preview twice here, once as the pointer passes over the corner and once for the tap, because Playwright taps within the first reply's round trip. A player's pointer rests on a corner for longer than a frame, so the tap finds the preview already kept.

### Frames during combat

The worked example's combat at Normal speed (the reveal, the damage and the fall, about 4.4 s), counting every animation frame:

| Browser | Frames per second | Longest gap | Gaps over 25 ms |
|---|---|---|---|
| Chromium 153 | 60.0 | 16.8 ms | 0 |
| Firefox 155 | 143.6 | 13.9 ms | 0 |
| WebKit 26.6 | 72.4 | 16.0 ms | 0 |

Without a display, each browser paces its frames its own way: Chromium at 60 a second, Firefox as fast as it can, WebKit at about 72. No gap between frames reached 17 ms in any of them, so the combat keeps up with 60 frames per second in all three. With Playwright's tracing on, WebKit had 27 to 29 gaps over 25 ms in each of three runs, and none in any of four runs without it. One earlier run without tracing had a single 35 ms gap in Firefox.
