//! The Phalanx rules engine.
//!
//! Phalanx is a turn-based game for two sides, Athens and Sparta, on a hexagonal board. This crate
//! implements the rules of `spec/phalanx-v1.md` exactly: deterministic, integer-only, free of
//! allocation on its hot paths, and equivariant under the board's twelve symmetries.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(
    clippy::float_arithmetic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable
)]

mod board;
mod hex;
mod ruleset;
mod symmetry;

pub use board::{Board, Tile};
pub use hex::{Dir, Facing, Group, Slot};
pub use ruleset::{KindStats, Params, Ruleset, RulesetError};
pub use symmetry::{Sym, Symmetric};
