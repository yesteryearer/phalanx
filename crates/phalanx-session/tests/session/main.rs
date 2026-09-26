//! The session's behaviour through its public API (design-m2-m3 section 1.5).

mod actions;
mod assign;
mod authority;
mod laws;
mod over;
mod secrecy;
mod start;
mod tree;
mod undo;
mod view;

use phalanx_core::{Labels, Ruleset};
use phalanx_session::Config;

/// The worked example (spec 3.9), Athens to move.
pub(crate) const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

/// The worked example with e5 on its last health: after `g5-g6:NW`, d4 and e4 do it 1 whatever the
/// picks, so it falls.
pub(crate) const Q39_E5_FALLS: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S1 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

/// A local test game under the standard rules, from the start.
pub(crate) fn local() -> Config {
    Config {
        rules: Ruleset::default(),
        labels: Labels {
            date: "2026-09-26".into(),
            athens: "Human".into(),
            sparta: "Human".into(),
            clock: "off".into(),
        },
        position: None,
        undo: true,
    }
}

/// An action in notation.
pub(crate) fn act(text: &str) -> phalanx_core::Action {
    Ruleset::default().parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// One side's picks in notation.
pub(crate) fn picks(text: &str) -> phalanx_core::Assignment {
    let parsed = Ruleset::default().parse::<(phalanx_core::Side, phalanx_core::Assignment)>(text);
    parsed.unwrap_or_else(|e| panic!("{text}: {e:?}")).1
}
