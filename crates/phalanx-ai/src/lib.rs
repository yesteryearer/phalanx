//! The Phalanx computer players and the plumbing for the owner's search (spec 6.6, 6.7, 7): the player
//! interface, section 7's one-move and uniform players, Phalanx as a game for the search, in which the
//! assignment step is a joint pick of both sides, a leaf value, and the arena where players meet.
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

mod arena;
mod eval;
mod game;
mod one_move;
mod player;
mod stand_in;
mod uniform;
mod value;

pub use arena::{Arena, ArenaError, ArenaErrorKind, Factory, GameResult, Report, Tally, elo};
pub use eval::{Terms, evaluate, score, terms};
pub use game::Phalanx;
pub use one_move::{OneMove, pick};
pub use player::Player;
pub use stand_in::stand_in;
pub use uniform::Uniform;
pub use value::Heuristic;
