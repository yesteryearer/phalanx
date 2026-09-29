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

mod action;
mod assignment;
mod board;
mod combat;
mod cursor;
mod formation;
mod hex;
mod list;
mod marks;
mod notation;
mod ppn;
mod preview;
mod record;
mod ruleset;
mod state;
mod symmetry;
#[cfg(test)]
mod testing;
mod turn;

pub use action::{Action, ActionError, LegalActions};
pub use assignment::{Assignment, Pick};
pub use board::{Board, Tile};
pub use combat::{AssignmentError, CombatReport, Hit, Options, Strike, Striker, Strikers};
pub use formation::{Support, WallLink};
pub use hex::{Bearing, Dir, Facing, Group, Slot};
pub use marks::Marks;
pub use notation::{Notation, ParseError, ParseErrorKind, Shown};
pub use preview::{Possible, Preview, Range};
pub use record::{Labels, Record, RecordError, RecordErrorKind, Turn};
pub use ruleset::{KindStats, Params, Ruleset, RulesetError, SupportRule, TallyRule};
pub use state::{Kind, Outcome, Phase, Piece, Reason, Side, State};
pub use symmetry::{Sym, Symmetric};
