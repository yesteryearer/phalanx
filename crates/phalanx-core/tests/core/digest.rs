//! A characterization of what the engine does, for optimisation work (design-search 4): a digest of
//! every ply of 1,000 uniformly random games, pinned from the engine before its first optimisation. An
//! optimisation must leave it unchanged.
//!
//! It hashes each position's notation (spec 5.5) and each combat's strikes, hits, removals and points,
//! not the types' internal layout, so an internal change that keeps the behaviour keeps the digest.

use std::fmt::Write as _;

use phalanx_core::{Ruleset, Side};

use crate::support::rng::{SplitMix64, random_game};

/// The digest of seeds 1 to 1,000, read from the engine at commit d834eb8, before any optimisation.
const DIGEST: u64 = 0xc287_143e_df75_a40e;

/// FNV-1a over `text`, continuing from `hash`.
fn fnv1a(hash: u64, text: &str) -> u64 {
    text.bytes().fold(hash, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn a_thousand_random_games_are_unchanged() {
    let rules = Ruleset::default();
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut line = String::new();
    for seed in 1..=1000 {
        let end = random_game(&rules, &mut SplitMix64::new(seed), |ply| {
            line.clear();
            let report = &ply.report;
            let _ = write!(
                line,
                "{} {:?} {:?} {:?} {:?}",
                rules.show(&ply.action),
                report.strikes(),
                report.hits(),
                report.removed(),
                report.scored()
            );
            for (side, picks) in Side::BOTH.into_iter().zip(ply.picks) {
                if !picks.picks().is_empty() {
                    let _ = write!(line, " [{}]", rules.show(&(side, picks)));
                }
            }
            let _ = write!(line, " {}", rules.show(&ply.after));
            hash = fnv1a(hash, &line);
        });
        hash = fnv1a(hash, &rules.show(&end).to_string());
    }
    assert_eq!(hash, DIGEST, "the digest is {hash:#018x}");
}
