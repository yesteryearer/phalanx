//! Small games whose answers are worked out by hand (spec 6.7), for proving a search before it plays
//! Phalanx: one-pile [`Nim`], and games given as tables ([`Explicit`]), among them a minimax tree,
//! matching pennies, a biased rock-paper-scissors, and a game that moves and then picks jointly. Every
//! payoff is an exact binary fraction, so every check on them is exact.
//!
//! Three more carry damage from round to round, as Phalanx does (design-diogenes 1.4): the [`Duel`],
//! whose first picks tie until the rounds that follow separate them; [`HeavyPennies`], whose mix changes
//! as health drops; and [`FocusOrSplit`], where one player spreads its strikes or does not.

mod duel;
mod explicit;
mod focus;
mod heavy_pennies;
mod nim;

pub use duel::{Duel, DuelState};
pub use explicit::{BIASED_RPS, Explicit, MINIMAX, MOVE_THEN_JOINT, PENNIES, Spot};
pub use focus::{FocusOrSplit, FocusState};
pub use heavy_pennies::{HeavyPennies, HeavyPenniesState};
pub use nim::{Nim, NimState};
