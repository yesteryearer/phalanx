//! Search for two-player, zero-sum games in which the players either move in turn or pick at the same
//! moment without seeing each other's pick (spec 6.7).
//!
//! The search works through the [`Game`] interface alone, so it is proven on the small games in [`toys`],
//! whose answers are worked out by hand, before it plays Phalanx. It is Monte Carlo tree search
//! ([`Search`], spec 6.8): PUCT where one player chooses, and regret matching+ where both pick blind.
//! Where a network guides it (spec 6.9), PUCT weighs each option with the network's prior, and in
//! self-play Dirichlet noise may be mixed into the root's priors (spec 6.10); or, under the Gumbel rules
//! (design-gumbel), the root samples a few candidates from the priors and halves them, and the lesson is
//! the improved policy. Around it this crate holds the interface, a seeded generator and a uniform playout.
//!
//! ```
//! use phalanx_search::toys::{Nim, NimState};
//! use phalanx_search::{Game, Node, Player, SplitMix64, playout};
//!
//! let nim = Nim { take: 3 };
//! let start = NimState { stones: 7, to_move: Player::First };
//! assert_eq!(nim.node(&start), Node::Move(Player::First));
//! let mut actions = Vec::new();
//! nim.actions(&start, &mut actions);
//! assert_eq!(actions, [1, 2, 3]);
//! // Random play from seed 0 takes 3, 2, 1 and 1: the second player takes the last stone.
//! assert_eq!(playout(&nim, &start, &mut SplitMix64::new(0), &mut actions), Some(-1.0));
//! ```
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
mod gumbel;
mod noise;
mod playout;
mod rng;
mod search;
pub mod toys;

pub use game::{Game, Node, Player};
pub use gumbel::{Gumbel, InteriorRule, RootRule};
pub use noise::{Alpha, RootNoise, dirichlet};
pub use playout::playout;
pub use rng::SplitMix64;
pub use search::{
    Choices, Evaluator, FirstPlay, Root, Search, SearchError, Settings, View, Weighed, draw, purify,
};
