//! Engine benchmarks (spec 11.5): random plies per second, and the calls a ply is made of. Run them at
//! low priority with `nice -n 19 cargo bench -p phalanx-core --bench engine`, and record the results in
//! BENCHMARKS.md.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use phalanx_core::{Action, Assignment, Ruleset, Side, State};

#[path = "../tests/core/support/rng.rs"]
mod rng;

/// The worked example (spec 3.9), Athens to move.
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

/// The throughput target: 10,000 uniformly random plies (count the legal actions, take a random one,
/// apply it, pick targets at random and resolve), starting a new game whenever one ends.
fn random_play(c: &mut Criterion) {
    let rules = Ruleset::default();
    let mut group = c.benchmark_group("random play");
    group.throughput(Throughput::Elements(10_000));
    group.bench_function("10,000 plies", |b| {
        b.iter(|| {
            rng::random_plies(&rules, 1, 10_000, |ply| {
                let _ = black_box(ply);
            });
        });
    });
    group.finish();
}

/// The calls a ply and the interface's preview are made of, on the worked example.
fn calls(c: &mut Criterion) {
    let rules = Ruleset::default();
    let start = rules.initial();
    let q39: State = rules.parse(Q39).expect("the worked example");
    let action: Action = rules.parse("g5-g6:NW").expect("an action");
    let combat = rules.apply_action(&q39, action).expect("a legal action");
    let pick = |text: &str| rules.parse::<(Side, Assignment)>(text).expect("picks").1;
    let (athens, sparta) = (pick("A: g6>f6"), pick("S: e5>e4"));
    c.bench_function("legal actions at the start", |b| {
        b.iter(|| rules.legal_actions(black_box(&start)).count());
    });
    c.bench_function("apply g5-g6:NW", |b| b.iter(|| rules.apply_action(black_box(&q39), action)));
    c.bench_function("preview g5-g6:NW", |b| b.iter(|| rules.preview(black_box(&q39), action)));
    c.bench_function("resolve the worked example", |b| {
        b.iter(|| rules.resolve_combat(black_box(&combat), &athens, &sparta));
    });
    c.bench_function("print and parse a position", |b| {
        b.iter(|| rules.parse::<State>(&rules.show(black_box(&q39)).to_string()));
    });
}

criterion_group!(benches, random_play, calls);
criterion_main!(benches);
