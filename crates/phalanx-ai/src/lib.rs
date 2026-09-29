//! The Phalanx computer players and the search's plumbing (spec 6.6–6.9, 7): the player interface,
//! section 7's one-move and uniform players, Phalanx as a game for the search, in which the assignment step
//! is a joint pick of both sides, a leaf value, Diogenes v0.1, the first search player, and v0.2, who takes
//! free damage at picks, Achilles v0.0, the scaffold of the first neural approach, with the pretend
//! network that stands in for his until one is trained, and the arena where players meet.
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

mod achilles;
mod arena;
mod diogenes;
mod eval;
mod game;
mod one_move;
mod player;
mod pretend;
mod stand_in;
mod uniform;
mod value;

pub use achilles::Achilles;
pub use arena::{Arena, ArenaError, ArenaErrorKind, Factory, GameResult, Report, Tally, elo};
pub use diogenes::{Diogenes, PURIFY};
pub use eval::{Terms, evaluate, score, terms};
pub use game::Phalanx;
pub use one_move::{OneMove, pick};
pub use player::Player;
pub use pretend::PretendNet;
pub use stand_in::stand_in;
pub use uniform::Uniform;
pub use value::Heuristic;
