//! The Diogenes ladder (design-achilles-v0.1 5.4): Achilles, his network served through a batcher, plays
//! a seeded pair at each rung, and the ladder repeats itself exactly; stopping it stops the climb.

use phalanx_ai::{Achilles, Player};
use phalanx_core::{Params, Ruleset, Side};
use phalanx_learn::ladder::{Ladder, LadderConfig, LadderError};
use phalanx_search::Settings;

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
