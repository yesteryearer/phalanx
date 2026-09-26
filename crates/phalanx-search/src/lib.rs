//! Search for two-player, zero-sum games in which the players either move in turn or pick at the same
//! moment without seeing each other's pick (spec 6.7).
//!
//! The search works through one small game interface, so it can be proven on toy games whose answers are
//! worked out by hand before it plays Phalanx. The owner writes the search itself. Around it this crate
//! holds the interface, a seeded generator and a uniform playout.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable
)]

mod game;
mod rng;
pub mod toys;

pub use game::{Game, Node, Player};
pub use rng::SplitMix64;
