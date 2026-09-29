//! A characterization of what the engine does, for optimisation work (design-search 4): a digest of
//! every ply of 1,000 uniformly random games, pinned from the engine before its first optimisation. An
//! optimisation must leave it unchanged.
//!
//! It hashes each position's notation (spec 5.5) and each combat's strikes, hits, removals and points,
//! not the types' internal layout, so an internal change that keeps the behaviour keeps the digest.

use std::fmt::Write as _;

use phalanx_core::{Ruleset, Side};

use crate::support::rng::{SplitMix64, random_game};

/// The digest of seeds 1 to 1,000 under rules v2, read from the engine at commit d834eb8, before any
/// optimisation.
const DIGEST_V2: u64 = 0xc287_143e_df75_a40e;

/// The same under rules v3 (design-v3-diogenes-v0.2), read when v3 came in.
const DIGEST_V3: u64 = 0xd109_cdd6_eeec_c3a6;

/// The same under rules v4, the default since (design-v4), read when v4 came in.
const DIGEST_V4: u64 = 0xab96_19bf_db80_05f9;

/// FNV-1a over `text`, continuing from `hash`.
fn fnv1a(hash: u64, text: &str) -> u64 {
    text.bytes().fold(hash, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn a_thousand_random_games_are_unchanged() {
    let [v2, v3]: [Ruleset; 2] = ["phalanx-v2", "phalanx-v3"].map(|id| id.parse().expect("an id"));
    let [under_v2, under_v3, under_v4] = [v2, v3, Ruleset::default()].map(|rules| digest(&rules));
    assert_eq!(under_v2, DIGEST_V2, "under v2 the digest is {under_v2:#018x}");
    assert_eq!(under_v3, DIGEST_V3, "under v3 the digest is {under_v3:#018x}");
    assert_eq!(under_v4, DIGEST_V4, "under v4 the digest is {under_v4:#018x}");
}

/// The digest of every ply of seeds 1 to 1,000 under `rules`.
fn digest(rules: &Ruleset) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut line = String::new();
    for seed in 1..=1000 {
        let end = random_game(rules, &mut SplitMix64::new(seed), |ply| {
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
    hash
}
