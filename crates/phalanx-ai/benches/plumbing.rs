//! Benchmarks of the calls the search makes (spec 11.5, design-search 3.4): the adapter, the leaf values
//! and the players, Diogenes' search itself (design-diogenes 4), and Achilles' search with the pretend
//! network (design-achilles 4). Run them at low priority with
//! `nice -n 19 cargo bench -p phalanx-ai --bench plumbing`, and record the results in BENCHMARKS.md.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use phalanx_ai::{Achilles, Heuristic, OneMove, Phalanx, Player, PretendNet, stand_in};
use phalanx_core::{Action, Side, State};
use phalanx_search::{
    Choices, Evaluator, Game, Player as Seat, Search, Settings, SplitMix64, playout,
};

/// The worked example (spec 3.9), Athens to move.
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

/// The positions every benchmark uses: the start, the worked example, and the worked example after
/// `g5-g6:NW`, where both sides owe a pick.
fn positions(game: &Phalanx) -> (State, State, State) {
    let rules = game.rules();
    let q39: State = rules.parse(Q39).expect("the worked example");
    let pick: Action = rules.parse("g5-g6:NW").expect("an action");
    (rules.initial(), q39, game.play(&q39, pick).expect("g5-g6:NW is legal"))
}

/// Phalanx as a game: listing the actions, an action that resolves at once, one that stops at the joint
/// pick, and the joint pick.
fn adapter(c: &mut Criterion) {
    let game = Phalanx::default();
    let (start, q39, joint) = positions(&game);
    let rules = game.rules();
    let quiet: Action = rules.parse("c2-c3:N").expect("an action");
    let pick: Action = rules.parse("g5-g6:NW").expect("an action");
    let mut actions = Vec::with_capacity(512);
    c.bench_function("actions at the start (221)", |b| {
        b.iter(|| {
            game.actions(black_box(&start), &mut actions);
            actions.len()
        });
    });
    c.bench_function("actions at the worked example (98)", |b| {
        b.iter(|| {
            game.actions(black_box(&q39), &mut actions);
            actions.len()
        });
    });
    c.bench_function("play c2-c3:N, which resolves at once", |b| {
        b.iter(|| game.play(black_box(&start), quiet));
    });
    c.bench_function("play g5-g6:NW, which stops at the joint pick", |b| {
        b.iter(|| game.play(black_box(&q39), pick));
    });
    c.bench_function("play_joint [0, 0] after g5-g6:NW", |b| {
        b.iter(|| game.play_joint(black_box(&joint), [0, 0]));
    });
}

/// The leaf values: sixteen whole uniform playouts from the start, listing every action or drawing each
/// with the core's sampler, and the heuristic value.
fn leaves(c: &mut Criterion) {
    let game = Phalanx::default();
    let (start, q39, _) = positions(&game);
    let rules = game.rules();
    let mut actions = Vec::with_capacity(512);
    let mut group = c.benchmark_group("uniform playouts");
    group.throughput(Throughput::Elements(16));
    group.bench_function("16 from the start", |b| {
        b.iter(|| {
            let mut total = 0.0_f32;
            for seed in 0..16 {
                total +=
                    playout(&game, black_box(&start), &mut SplitMix64::new(seed), &mut actions)
                        .unwrap_or(0.0);
            }
            total
        });
    });
    group.bench_function("16 from the start, drawn with the core's sampler", |b| {
        b.iter(|| {
            let mut total = 0.0_f32;
            for seed in 0..16 {
                total += game.playout(black_box(&start), &mut SplitMix64::new(seed)).unwrap_or(0.0);
            }
            total
        });
    });
    group.finish();
    let heuristic = Heuristic::default();
    c.bench_function("heuristic value at the start", |b| {
        b.iter(|| heuristic.value(rules, black_box(&start)));
    });
    c.bench_function("heuristic value at the worked example", |b| {
        b.iter(|| heuristic.value(rules, black_box(&q39)));
    });
}

/// The players: the stand-in picks, and a one-move decision.
fn players(c: &mut Criterion) {
    let game = Phalanx::default();
    let (start, q39, joint) = positions(&game);
    let rules = game.rules();
    c.bench_function("stand-in picks for both sides after g5-g6:NW", |b| {
        b.iter(|| Side::BOTH.map(|side| stand_in(rules, black_box(&joint), side)));
    });
    let mut one_move = OneMove::new(rules.clone(), 1, 1.5);
    c.bench_function("one-move decision at the start (221 actions)", |b| {
        b.iter(|| one_move.choose_action(black_box(&start)));
    });
    c.bench_function("one-move decision at the worked example (98 actions)", |b| {
        b.iter(|| one_move.choose_action(black_box(&q39)));
    });
}

/// Diogenes' search (spec 6.8): 1,000 simulations from the start and from the worked example, counted in
/// simulations per second.
fn searches(c: &mut Criterion) {
    let game = Phalanx::default();
    let (start, q39, _) = positions(&game);
    let mut search = Search::new(Settings { simulations: 1_000, ..Settings::default() });
    let mut heuristic = Heuristic::default();
    let mut group = c.benchmark_group("Diogenes' search");
    group.throughput(Throughput::Elements(1_000));
    for (name, position) in [("from the start", start), ("from the worked example", q39)] {
        group.bench_function(format!("1,000 simulations {name}"), |b| {
            b.iter(|| {
                let _ = search.run(
                    &game,
                    black_box(&position),
                    &mut heuristic,
                    &mut SplitMix64::new(1),
                );
                search.best()
            });
        });
    }
    group.finish();
}

/// Achilles' search (spec 6.9): 100 simulations from the start and from the worked example, guided and
/// valued by the pretend network, counted in simulations per second; and one call of the pretend network,
/// which weighs every action by the leaf value it reaches.
fn guided(c: &mut Criterion) {
    let game = Phalanx::default();
    let (start, q39, _) = positions(&game);
    let mut search = Search::new(Settings { simulations: 100, ..Achilles::settings() });
    let mut net = PretendNet::default();
    let mut group = c.benchmark_group("Achilles' search");
    group.throughput(Throughput::Elements(100));
    for (name, position) in [("from the start", start), ("from the worked example", q39)] {
        group.bench_function(format!("100 simulations {name}"), |b| {
            b.iter(|| {
                let _ = search.run(&game, black_box(&position), &mut net, &mut SplitMix64::new(1));
                search.best()
            });
        });
    }
    group.finish();
    let (mut actions, mut priors) = (Vec::with_capacity(512), Vec::with_capacity(512));
    for (name, position) in [("the start (221 actions)", start), ("the worked example (98)", q39)] {
        game.actions(&position, &mut actions);
        c.bench_function(&format!("pretend network at {name}"), |b| {
            b.iter(|| {
                let choices = Choices::Actions(Seat::First, &actions);
                net.evaluate(&game, black_box(&position), choices, &mut priors)
            });
        });
    }
}

criterion_group!(benches, adapter, leaves, players, searches, guided);
criterion_main!(benches);
