//! Spec 11.2's criterion for the one-move player: at least 195 wins in 200 games against the uniform
//! player (design-search A7), through the arena, 100 pairs from seed 1. It plays 200 whole games, so it
//! runs in release builds only: `cargo test --release -p phalanx-ai`, as CI does.

use phalanx_ai::{Arena, OneMove, Player, Uniform};
use phalanx_core::Ruleset;

#[test]
#[cfg_attr(debug_assertions, ignore = "200 whole games: run with cargo test --release")]
fn one_move_beats_random_play() {
    let rules = Ruleset::default();
    let one_move = |seed| Box::new(OneMove::new(rules.clone(), seed, 1.5)) as Box<dyn Player>;
    let uniform = |seed| Box::new(Uniform::new(rules.clone(), seed)) as Box<dyn Player>;
    let arena = Arena { pairs: 100, seed: 1, ..Arena::default() };
    let tally = arena.run(&one_move, &uniform).expect("a clean match").tally();
    assert!(tally.results[0] >= 195, "{}", tally.describe("one-move"));
}
