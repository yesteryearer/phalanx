//! The games the browser's end-to-end tests play (spec 11.2): seeded, uniformly random games the engine
//! plays itself, kept in `tests/reference/browser-games.tsv`. The file must hold what the engine plays
//! now; `PHALANX_BLESS=1` rewrites it.

use std::fmt::Write as _;

use phalanx_core::{Marks, Reason, Ruleset, Side};

use crate::support::rng::{SplitMix64, random_game};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/reference/browser-games.tsv");

/// The first four games, in seed order, that end on the centre or by annihilation, and in which both
/// sides pick a target: one row per turn, with its action, each side's picks and its marks.
fn browser_games() -> String {
    let rules = Ruleset::default();
    let mut out = String::from(concat!(
        "# Games for the browser tests, played by the engine: uniformly random, from the standard start.\n",
        "# Written by crates/phalanx-core/tests/core/games.rs, which checks the file on every run and\n",
        "# rewrites it under PHALANX_BLESS=1. Columns: game (its seed), turn, action, Athens' picks, Sparta's,\n",
        "# and the turn's marks.\n",
    ));
    let mut found = 0;
    for seed in 1u64.. {
        if found == 4 {
            break;
        }
        let mut turns = Vec::new();
        let end = random_game(&rules, &mut SplitMix64::new(seed), |ply| {
            turns.push((ply.action, ply.picks, Marks::of(&ply.report)));
        });
        let decisive = end
            .outcome()
            .is_some_and(|o| matches!(o.reason, Reason::Centre | Reason::Annihilation));
        let both_pick = Side::BOTH.map(|side| {
            turns
                .iter()
                .any(|(_, picks, _)| !picks[usize::from(side == Side::Sparta)].picks().is_empty())
        });
        if !decisive || both_pick != [true, true] {
            continue;
        }
        found += 1;
        for (i, (action, picks, marks)) in turns.iter().enumerate() {
            let [athens, sparta] = Side::BOTH.map(|side| {
                let assignment = picks[usize::from(side == Side::Sparta)];
                if assignment.picks().is_empty() {
                    String::new()
                } else {
                    rules.show(&(side, assignment)).to_string()
                }
            });
            let (action, marks) = (rules.show(action), rules.show(marks));
            writeln!(out, "s{seed}\t{}\t{action}\t{athens}\t{sparta}\t{marks}", i + 1)
                .expect("a string takes it");
        }
    }
    out
}

#[test]
fn the_browser_games_are_the_engines() {
    let games = browser_games();
    if std::env::var_os("PHALANX_BLESS").is_some() {
        std::fs::write(PATH, &games).expect("the reference folder is writable");
    }
    let file = std::fs::read_to_string(PATH).unwrap_or_default();
    assert!(file == games, "{PATH} is not what the engine plays now; PHALANX_BLESS=1 rewrites it");
}
