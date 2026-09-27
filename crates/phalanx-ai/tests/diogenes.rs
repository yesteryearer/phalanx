//! Diogenes v0.1 (design-diogenes 3.4): a won game finished, kills where both sides choose, legal
//! choices, the same choices from the same seed, and, in release builds, games against random play.

use phalanx_ai::{Arena, Diogenes, Phalanx, Player, Uniform};
use phalanx_core::{Action, Phase, Ruleset, Side, State};
use phalanx_search::{Game, Node, Player as Seat, Root, Settings, SplitMix64};

/// The worked example (spec 3.9), Athens to move.
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

fn diogenes(simulations: u32, seed: u64) -> Diogenes {
    Diogenes::new(Ruleset::default(), seed, Settings { simulations, ..Settings::default() })
}

#[test]
fn a_won_game_is_finished() {
    // Three moves kill e5 through its rear for the win at once (design-search A6).
    let rules = Ruleset::default();
    let s: State = rules.parse("A M 7 0-0 AHe6N4 SHe5S2").unwrap();
    let action = diogenes(1_000, 1).choose_action(&s).expect("an action");
    let shown = rules.show(&action).to_string();
    assert!(["e6:SE", "e6:S", "e6-f6:S"].contains(&shown.as_str()), "{shown}");
}

#[test]
fn where_both_sides_choose_each_kills() {
    // Athens' e3 hits e4's front for 0 (option 0) or f4's rear for 2, which kills it (option 1). Sparta's
    // e7 has the same choice turned half round: e6's front for 0, or a kill on d6. At the leaves either
    // kill is worth 0.48 more against either reply, so both kill.
    let game = Phalanx::default();
    let rules = game.rules();
    let joint: State = rules.parse("A C 5 0-0 AHe3N4 AHd6S1 AHe6N4 SHe4S4 SHf4N1 SHe7S4").unwrap();
    assert_eq!(game.node(&joint), Node::Joint([2, 2]), "both sides choose");
    let pick = |side| {
        let mut d = diogenes(2_000, 1);
        let picks = d.choose_assignment(&joint, side);
        assert_eq!(d.search().root(), Some(Root::Pair([2, 2])));
        rules.show(&(side, picks)).to_string()
    };
    assert_eq!(pick(Side::Athens), "A: e3>f4");
    assert_eq!(pick(Side::Sparta), "S: e7>d6");
}

#[test]
fn where_only_one_side_chooses_it_is_that_sides_decision() {
    let rules = Ruleset::default();
    let mut d = diogenes(200, 1);
    // Athens' e4 can kill f5 or wound e5; Sparta has no striker at all.
    let combat: State = rules.parse("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1").unwrap();
    let picks = d.choose_assignment(&combat, Side::Athens);
    assert_eq!(rules.validate_assignment(&combat, Side::Athens, &picks), Ok(()));
    assert_eq!(d.search().root(), Some(Root::Pick(Seat::First)));
    assert!(d.choose_assignment(&combat, Side::Sparta).picks().is_empty(), "Sparta has no choice");
    assert_eq!(d.choose_action(&combat), None, "a combat is pending");
    let q39: State = rules.parse(Q39).unwrap();
    assert!(d.choose_assignment(&q39, Side::Athens).picks().is_empty(), "no combat is pending");
}

/// Positions along `games` seeded uniform games, every `every`th, and the joint picks the actions lead to.
fn positions(games: u64, every: usize) -> Vec<State> {
    let game = Phalanx::default();
    let mut found = Vec::new();
    for seed in 0..games {
        let mut uniform = Uniform::new(game.rules().clone(), seed);
        let mut s = game.rules().initial();
        let mut ply = 0;
        while s.phase() == Phase::Move {
            let action = uniform.choose_action(&s).expect("an action");
            let next = game.play(&s, action).expect("a legal action");
            if ply % every == 0 {
                found.push(s);
            }
            if matches!(game.node(&next), Node::Joint(_)) {
                found.push(next);
            }
            s = match game.node(&next) {
                Node::Joint([athens, sparta]) => {
                    let mut rng = SplitMix64::new(seed + ply as u64);
                    let draw = |n: u32, rng: &mut SplitMix64| {
                        u32::try_from(rng.below(u64::from(n))).unwrap()
                    };
                    game.play_joint(&next, [draw(athens, &mut rng), draw(sparta, &mut rng)])
                        .unwrap()
                }
                _ => next,
            };
            ply += 1;
        }
    }
    found
}

#[test]
fn every_choice_is_legal() {
    let rules = Ruleset::default();
    let mut d = diogenes(64, 3);
    let states = positions(3, 8);
    assert!(states.len() > 30, "only {} positions", states.len());
    for s in &states {
        match s.phase() {
            Phase::Move => {
                let action: Action = d.choose_action(s).expect("an action");
                assert!(
                    rules.apply_action(s, action).is_ok(),
                    "{}: {}",
                    rules.show(s),
                    rules.show(&action)
                );
            }
            Phase::Combat => {
                for side in Side::BOTH {
                    if rules.strikers(s).choosers(side).next().is_some() {
                        let picks = d.choose_assignment(s, side);
                        assert_eq!(
                            rules.validate_assignment(s, side, &picks),
                            Ok(()),
                            "{}",
                            rules.show(s)
                        );
                    }
                }
            }
            Phase::Over(_) => {}
        }
    }
}

#[test]
fn the_same_seed_makes_the_same_choices() {
    let states = positions(1, 20);
    let choices = |seed| {
        let mut d = diogenes(100, seed);
        states
            .iter()
            .map(|s| match s.phase() {
                Phase::Move => format!("{:?}", d.choose_action(s).expect("an action")),
                _ => format!("{:?}", Side::BOTH.map(|side| d.choose_assignment(s, side))),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(choices(9), choices(9));
}

/// Diogenes at 1,000 simulations against the uniform player, 5 pairs from seed 1: at least 9 of 10 games.
/// The budget is above any position's number of moves (at most 281 in 1,000 random games), so every move
/// at the root gets a visit.
/// It plays whole games, so it runs in release builds only: `cargo test --release -p phalanx-ai`, as CI
/// does.
#[test]
#[cfg_attr(debug_assertions, ignore = "whole games: run with cargo test --release")]
fn diogenes_beats_random_play() {
    let rules = Ruleset::default();
    let settings = Settings { simulations: 1_000, ..Settings::default() };
    let diogenes = |seed| Box::new(Diogenes::new(rules.clone(), seed, settings)) as Box<dyn Player>;
    let uniform = |seed| Box::new(Uniform::new(rules.clone(), seed)) as Box<dyn Player>;
    let arena = Arena { pairs: 5, seed: 1, ..Arena::default() };
    let tally = arena.run(&diogenes, &uniform).expect("a clean match").tally();
    assert!(tally.results[0] >= 9, "{}", tally.describe("diogenes"));
}
