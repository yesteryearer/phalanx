//! End-of-turn rules (spec 3.5, 3.8): holding the centre, and adjudication at the round limit.

use core::cmp::Ordering;

use crate::hex::Dir;
use crate::ruleset::Ruleset;
use crate::state::{Phase, Side, State};

/// Ends the turn after its combat. Slice S15 adds annihilation, the round limit and the scoring moment.
pub(crate) fn finish(rules: &Ruleset, mut s: State) -> (State, Option<Side>) {
    let _ = rules;
    s.turn += 1;
    s.phase = Phase::Move;
    (s, None)
}

/// Whether `side` holds the centre: one of its pieces stands on it and no enemy piece stands next to it.
pub(crate) fn holds_centre(rules: &Ruleset, s: &State, side: Side) -> bool {
    let board = rules.board();
    let centre = board.centre();
    let owner = |t| s.piece_at(t).map(|(owner, _)| owner);
    owner(centre) == Some(side)
        && Dir::ALL
            .iter()
            .all(|&d| board.neighbour(centre, d).is_none_or(|t| owner(t) != Some(side.other())))
}

/// The winner at the round limit: more points, then more pieces. `None` is a draw.
pub(crate) fn adjudicate(s: &State) -> Option<Side> {
    let standing = |side: Side| (s.points(side), s.pieces(side).len());
    match standing(Side::Athens).cmp(&standing(Side::Sparta)) {
        Ordering::Greater => Some(Side::Athens),
        Ordering::Less => Some(Side::Sparta),
        Ordering::Equal => None,
    }
}
