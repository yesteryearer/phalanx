//! The player interface (spec 6.6).

use phalanx_core::{Action, Assignment, Side, State};

/// A player of either side: the one-move and uniform players now, and the search's player and trained
/// networks later.
///
/// It sees only the core [`State`], which holds no hidden information: pending picks live in the
/// session, never in the state, so a player cannot see the other side's picks before the reveal. Players
/// are seeded and deterministic.
pub trait Player {
    /// The action to play in `s`, or `None` when `s` does not await one.
    fn choose_action(&mut self, s: &State) -> Option<Action>;

    /// `side`'s picks for the combat pending in `s`: none when it has no striker with two options.
    fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment;
}
