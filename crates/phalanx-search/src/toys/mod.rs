//! Small games whose answers are worked out by hand (spec 6.7), for proving a search before it plays
//! Phalanx: one-pile [`Nim`], and games given as tables ([`Explicit`]), among them a minimax tree,
//! matching pennies, a biased rock-paper-scissors, and a game that moves and then picks jointly. Every
//! payoff is an exact binary fraction, so every check on them is exact.

mod explicit;
mod nim;

pub use explicit::{BIASED_RPS, Explicit, MINIMAX, MOVE_THEN_JOINT, PENNIES, Spot};
pub use nim::{Nim, NimState};
