//! The Diogenes ladder (design-achilles-v0.1 5.4): Achilles, his network served through a batcher, plays
//! a seeded pair at each rung, and the ladder repeats itself exactly; stopping it stops the climb.

use phalanx_ai::{Achilles, Player};
use phalanx_core::{Params, Ruleset, Side};
use phalanx_learn::book::{awaits_move, random_opening};
use phalanx_learn::ladder::{Ladder, LadderConfig, LadderError};
use phalanx_learn::record::Decision;
use phalanx_search::{Gumbel, InteriorRule, RootRule, Settings};

mod common;
use common::{VARIED, serve};

/// The small board: radius 2, three pieces a side, and one point wins.
fn small() -> Ruleset {
    Ruleset::new(Params {
        radius: 2,
        pieces_per_side: 3,
        start_row: 2,
        points_to_win: 1,
        ..Params::default()
    })
    .expect("a valid ruleset")
}

fn config() -> LadderConfig {
    LadderConfig {
        rules: small(),
        achilles: Settings { simulations: 4, ..Achilles::settings() },
        extras: true,
        rungs: vec![3, 6],
        pairs: 1,
        seed: 5,
        threads: 2,
        book: Vec::new(),
    }
}

#[test]
fn the_standard_rungs() {
    assert_eq!(LadderConfig::RUNGS, [1_000, 3_000, 10_000, 30_000, 100_000, 300_000]);
}

#[test]
fn each_rung_plays_a_pair_and_the_ladder_repeats_itself() {
    let climb = || {
        let ladder = Ladder::start(config());
        let _ = serve(ladder.batcher(), 8, &VARIED);
        ladder.finish().expect("a whole ladder")
    };
    let rungs = climb();
    assert_eq!(rungs.iter().map(|r| r.simulations).collect::<Vec<_>>(), [3, 6]);
    for rung in &rungs {
        let sides: Vec<Side> = rung.report.games.iter().map(|g| g.x_side).collect();
        assert_eq!(sides, [Side::Athens, Side::Sparta], "Achilles plays each side once");
        for game in &rung.report.games {
            assert!(game.turns >= 1);
        }
    }
    assert_eq!(climb(), rungs);
}

#[test]
fn achilles_climbs_with_the_gumbel_rules_and_repeats_himself() {
    // The ladder's Achilles under the Gumbel root without its noise (design-gumbel M7): a deterministic
    // climb, with his moves the finalists.
    let gumbel = || LadderConfig {
        achilles: Settings {
            simulations: 4,
            root: RootRule::Gumbel,
            interior: InteriorRule::Gumbel,
            gumbel: Gumbel { candidates: 2, noise: false, ..Gumbel::PAPER },
            ..Achilles::settings()
        },
        ..config()
    };
    let climb = || {
        let ladder = Ladder::start(gumbel());
        let _ = serve(ladder.batcher(), 8, &VARIED);
        ladder.finish().expect("a whole ladder")
    };
    let rungs = climb();
    assert_eq!(rungs.len(), 2);
    for rung in &rungs {
        assert_eq!(rung.report.games.len(), 2);
        for game in &rung.report.games {
            assert!(game.turns >= 1);
        }
    }
    assert_eq!(climb(), rungs);
}

#[test]
fn a_book_gives_every_rung_a_pair_from_each_opening() {
    // The first two random openings of two decisions on the small board that leave a game to play (seeds
    // 1 and 2 reach the centre and end it): each rung plays a pair from each, four games, every one
    // ending at turn three or later, and the climb repeats itself.
    let rules = small();
    let openings: Vec<Vec<Decision>> = (1..)
        .map(|seed| random_opening(&rules, seed, 2))
        .filter(|(_, reached)| awaits_move(reached))
        .map(|(decisions, _)| decisions)
        .take(2)
        .collect();
    assert!(openings.iter().all(|o| o.len() == 2), "{openings:?}");
    let with_book = || LadderConfig { book: openings.clone(), ..config() };
    let climb = || {
        let ladder = Ladder::start(with_book());
        let _ = serve(ladder.batcher(), 8, &VARIED);
        ladder.finish().expect("a whole ladder")
    };
    let rungs = climb();
    assert_eq!(rungs.len(), 2);
    for rung in &rungs {
        assert_eq!(rung.report.games.len(), 4);
        let sides: Vec<Side> = rung.report.games.iter().map(|g| g.x_side).collect();
        assert_eq!(sides, [Side::Athens, Side::Sparta, Side::Athens, Side::Sparta]);
        assert!(rung.report.games.iter().all(|g| g.turns >= 3), "{:?}", rung.report.games);
    }
    assert_eq!(climb(), rungs);
    // An opening that ends the game, or one the rules refuse, stops the ladder before it starts.
    let (finished, reached) = random_opening(&rules, 1, 2);
    assert!(reached.outcome().is_some());
    let illegal = vec![openings[0][0]; 2];
    for bad in [finished, illegal] {
        let ladder =
            Ladder::start(LadderConfig { book: vec![openings[1].clone(), bad], ..config() });
        let _ = serve(ladder.batcher(), 8, &VARIED);
        assert_eq!(ladder.finish(), Err(LadderError::Book(1)));
    }
}

#[test]
fn stopping_the_ladder_stops_the_climb() {
    let ladder = Ladder::start(config());
    ladder.stop();
    let _ = serve(ladder.batcher(), 8, &VARIED);
    assert!(matches!(ladder.finish(), Err(LadderError::Arena(3, _))), "Achilles cannot move");
}

#[test]
fn achilles_v0_is_still_guided_by_the_pretend_network() {
    let mut v0 = Achilles::new(small(), 1, Settings { simulations: 4, ..Achilles::settings() });
    let _: &phalanx_ai::PretendNet = v0.net();
    assert!(v0.choose_action(&small().initial()).is_some());
}
