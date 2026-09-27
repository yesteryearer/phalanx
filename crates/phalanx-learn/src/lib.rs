//! Training support for Achilles' network (spec 10, design-achilles-v0.1): everything the Python trainer
//! asks of the engine.
//!
//! - [`encode`]: the network's view of a position, 26 features per tile and 13 whole-board numbers from
//!   the side to act's view, the moves' slots and the picks' triples, and the tables of move geometry
//!   and displacements the network reads them with.
//!
//! The rules engine stays integer-only; the floats live here.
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

pub mod encode;
