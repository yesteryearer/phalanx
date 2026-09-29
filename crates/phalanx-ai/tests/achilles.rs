//! Achilles v0.0 (design-achilles 3.4): his settings, a won game finished, his first trip to the pretend
//! network's favourite, kills where both sides choose, legal choices, the same choices from the same seed,
//! and, in release builds, games against random play.

use phalanx_ai::{Achilles, Arena, Phalanx, Player, PretendNet, Uniform};
use phalanx_core::{Action, Phase, Ruleset, Side, State};
use phalanx_search::{
    Choices, Evaluator, FirstPlay, Game, Node, Player as Seat, Root, Settings, SplitMix64,
};

/// The worked example (spec 3.9), Athens to move.
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

fn achilles(simulations: u32, seed: u64) -> Achilles {
    Achilles::new(Ruleset::default(), seed, Settings { simulations, ..Achilles::settings() })
}

#[test]
fn his_settings_are_alphazero_s() {
    let s = Achilles::settings();
    assert_eq!(
        (s.simulations, s.c_init, s.c_base, s.first_play, s.even_share, s.table_limit),
        (800, 1.25, 19_652.0, FirstPlay::Fixed(0.0), 0.1, 64)
    );
}

/// He searches the plain game: the free-damage filter on picks is Diogenes v0.2's, never his
/// (design-v3-diogenes-v0.2 D5).
#[test]
fn his_picks_are_never_filtered() {
    let rules = Ruleset::default();
    assert_eq!(achilles(1, 1).game(), &Phalanx::new(rules.clone()));
    let guided = Achilles::guided_by(rules.clone(), 1, Achilles::settings(), PretendNet::default());
    assert_eq!(guided.game(), &Phalanx::new(rules));
}

#[test]
fn a_won_game_is_finished() {
    // Three moves kill e5 through its rear for the win at once (design-search A6).
    let rules = Ruleset::default();
    let s: State = rules.parse("A M 7 0-0 AHe6N4 SHe5S2").unwrap();
    let action = achilles(200, 1).choose_action(&s).expect("an action");
    let shown = rules.show(&action).to_string();
    assert!(["e6:SE", "e6:S", "e6-f6:S"].contains(&shown.as_str()), "{shown}");
}

#[test]
fn his_first_trip_goes_to_the_strongest_prior() {
    let game = Phalanx::default();
    let q39: State = game.rules().parse(Q39).unwrap();
    let mut actions = Vec::new();
    game.actions(&q39, &mut actions);
    let mut priors = Vec::new();
    let _ = PretendNet::default().evaluate(
        &game,
        &q39,
        Choices::Actions(Seat::First, &actions),
        &mut priors,
    );
    let favourite = (0..actions.len()).max_by(|&i, &j| priors[i].total_cmp(&priors[j])).unwrap();
    let mut a = achilles(1, 1);
    let played: Action = a.choose_action(&q39).expect("an action");
    assert_eq!(played, actions[favourite]);
    assert_eq!(game.rules().show(&played).to_string(), "g5-f5:NW");
    let search = a.search();
    assert_eq!((search.nodes(), search.simulations()), (2, 1), "the root and one child");
    let option = u32::try_from(favourite).unwrap();
    assert_eq!(search.visits(option), 1);
}

#[test]
fn where_both_sides_choose_each_kills() {
    // Design-diogenes P6: Athens' e3 kills f4 through its rear (option 1), or hits e4's front for 0; Sparta's
    // e7 has the same choice turned half round, and kills d6 (option 1). Guided, the search finds Sparta's two
    // replies closer than Diogenes does, 0.02 apart instead of 0.16 at 2,000 simulations, so its average mix
    // settles more slowly: 0.75 on the kill at 2,000, and 0.99 at 10,000 (design-achilles A4).
    let game = Phalanx::default();
    let rules = game.rules();
    let joint: State = rules.parse("A C 5 0-0 AHe3N4 AHd6S1 AHe6N4 SHe4S4 SHf4N1 SHe7S4").unwrap();
    assert_eq!(game.node(&joint), Node::Joint([2, 2]), "both sides choose");
    let pick = |side| {
        let mut a = achilles(10_000, 1);
        let picks = a.choose_assignment(&joint, side);
        assert_eq!(a.search().root(), Some(Root::Pair([2, 2])));
        let seat = if side == Side::Athens { Seat::First } else { Seat::Second };
        let mut mix = Vec::new();
        a.search().mix(seat, &mut mix);
        assert!(mix[1] >= 0.98, "{side:?}'s mix {mix:?}");
        rules.show(&(side, picks)).to_string()
    };
    assert_eq!(pick(Side::Athens), "A: e3>f4");
    assert_eq!(pick(Side::Sparta), "S: e7>d6");
}

#[test]
fn he_owes_only_what_the_position_asks() {
    let rules = Ruleset::default();
    let mut a = achilles(50, 1);
    // Athens' e4 can kill f5 or wound e5; Sparta has no striker at all.
    let combat: State = rules.parse("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1").unwrap();
    assert_eq!(a.choose_action(&combat), None, "a combat is pending");
    assert!(a.choose_assignment(&combat, Side::Sparta).picks().is_empty(), "Sparta has no choice");
    let picks = a.choose_assignment(&combat, Side::Athens);
    assert_eq!(rules.validate_assignment(&combat, Side::Athens, &picks), Ok(()));
    assert_eq!(a.search().root(), Some(Root::Pick(Seat::First)));
    let q39: State = rules.parse(Q39).unwrap();
    assert!(a.choose_assignment(&q39, Side::Athens).picks().is_empty(), "no combat is pending");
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
    let mut a = achilles(32, 3);
    let states = positions(2, 10);
    assert!(states.len() > 20, "only {} positions", states.len());
    for s in &states {
        match s.phase() {
            Phase::Move => {
                let action: Action = a.choose_action(s).expect("an action");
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
                        let picks = a.choose_assignment(s, side);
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
        let mut a = achilles(50, seed);
        states
            .iter()
            .map(|s| match s.phase() {
                Phase::Move => format!("{:?}", a.choose_action(s).expect("an action")),
                _ => format!("{:?}", Side::BOTH.map(|side| a.choose_assignment(s, side))),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(choices(9), choices(9));
}

/// Achilles at 200 simulations against the uniform player, 5 pairs from seed 1: at least 9 of 10 games.
/// It plays whole games, so it runs in release builds only: `cargo test --release -p phalanx-ai`, as CI
/// does.
#[test]
#[cfg_attr(debug_assertions, ignore = "whole games: run with cargo test --release")]
fn achilles_beats_random_play() {
    let rules = Ruleset::default();
    let settings = Settings { simulations: 200, ..Achilles::settings() };
    let achilles = |seed| Box::new(Achilles::new(rules.clone(), seed, settings)) as Box<dyn Player>;
    let uniform = |seed| Box::new(Uniform::new(rules.clone(), seed)) as Box<dyn Player>;
    let arena = Arena { pairs: 5, seed: 1, ..Arena::default() };
    let tally = arena.run(&achilles, &uniform).expect("a clean match").tally();
    assert!(tally.results[0] >= 9, "{}", tally.describe("achilles"));
}
