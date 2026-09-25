//! Actions (spec 3.6, 5.3, 10.2): a step or a turn in place, their notation and their indices.

use core::fmt;

use crate::board::{Board, Tile};
use crate::cursor::Cursor;
use crate::hex::{Dir, Facing};
use crate::notation::{Notation, ParseError, ParseErrorKind};
use crate::ruleset::Ruleset;
use crate::state::Side;
use crate::symmetry::{Sym, Symmetric};

/// What a side does on its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub enum Action {
    /// Turn the piece on `tile` to `facing`, without moving.
    Turn {
        /// Where the piece stands.
        tile: Tile,
        /// Its new facing.
        facing: Facing,
    },
    /// Step the piece on `from` one tile in direction `dir`, then face `facing`.
    Step {
        /// Where the piece starts.
        from: Tile,
        /// The direction of the step.
        dir: Dir,
        /// The facing on the new tile.
        facing: Facing,
    },
}

/// Actions per tile in the index space: 7 slots (turn, or a step in one of 6 directions) × 6 facings.
const PER_TILE: u16 = 42;

impl Action {
    /// The tile of the acting piece.
    pub const fn piece(self) -> Tile {
        match self {
            Action::Turn { tile, .. } | Action::Step { from: tile, .. } => tile,
        }
    }

    /// The facing after the action.
    pub const fn facing(self) -> Facing {
        match self {
            Action::Turn { facing, .. } | Action::Step { facing, .. } => facing,
        }
    }

    /// The absolute index (spec 10.2): `tile × 42 + slot × 6 + facing`, where slot 0 is a turn and
    /// `1 + k` a step in direction `k`.
    pub const fn index(self) -> u16 {
        let (tile, slot, facing) = match self {
            Action::Turn { tile, facing } => (tile, 0, facing),
            Action::Step { from, dir, facing } => (from, 1 + dir.index(), facing),
        };
        tile.index() as u16 * PER_TILE + slot as u16 * 6 + facing.index() as u16
    }

    /// The action with absolute index `index` on `board`, if the index is in range. The action need not
    /// be legal in any position.
    pub fn from_index(board: &Board, index: u16) -> Option<Action> {
        let tile = board.tile_at(u8::try_from(index / PER_TILE).ok()?)?;
        let facing = Facing::new(u8::try_from(index % 6).ok()?);
        Some(match (index % PER_TILE) / 6 {
            0 => Action::Turn { tile, facing },
            slot => {
                Action::Step { from: tile, dir: Dir::new(u8::try_from(slot - 1).ok()?), facing }
            }
        })
    }

    /// The index as the acting side sees it (spec 10.1–10.2): Sparta's actions are rotated a half
    /// turn first, so both sides share one index space.
    pub fn perspective_index(self, board: &Board, side: Side) -> u16 {
        match side {
            Side::Athens => self.index(),
            Side::Sparta => self.map(Sym::ROT180, board).index(),
        }
    }
}

impl Symmetric for Action {
    fn map(&self, g: Sym, board: &Board) -> Action {
        match *self {
            Action::Turn { tile, facing } => {
                Action::Turn { tile: tile.map(g, board), facing: g.facing(facing) }
            }
            Action::Step { from, dir, facing } => {
                Action::Step { from: from.map(g, board), dir: g.dir(dir), facing: g.facing(facing) }
            }
        }
    }
}

impl Notation for Action {
    fn write(&self, rules: &Ruleset, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let board = rules.board();
        match *self {
            Action::Turn { tile, facing } => write!(out, "{}:{}", board.name(tile), facing.code()),
            Action::Step { from, dir, facing } => match board.neighbour(from, dir) {
                Some(to) => {
                    write!(out, "{}-{}:{}", board.name(from), board.name(to), facing.code())
                }
                None => write!(out, "{}-?:{}", board.name(from), facing.code()),
            },
        }
    }

    fn parse(rules: &Ruleset, text: &str) -> Result<Action, ParseError> {
        use ParseErrorKind::{Expected, NotAdjacent, UnknownTile};
        let board = rules.board();
        let mut c = Cursor::new(text);
        let (from, used) = board.parse_tile_prefix(c.rest()).ok_or(c.error(UnknownTile))?;
        c.advance(used);
        let step = if c.eat(b'-') {
            let to_at = c.at();
            let (to, used) = board.parse_tile_prefix(c.rest()).ok_or(c.error(UnknownTile))?;
            c.advance(used);
            let dir = Dir::ALL
                .into_iter()
                .find(|&d| board.neighbour(from, d) == Some(to))
                .ok_or(Cursor::error_at(to_at, NotAdjacent))?;
            Some(dir)
        } else {
            None
        };
        c.expect(b':', ":")?;
        let code = core::str::from_utf8(c.rest()).unwrap_or("");
        let facing = Facing::from_code(code).ok_or(c.error(Expected("facing")))?;
        Ok(match step {
            Some(dir) => Action::Step { from, dir, facing },
            None => Action::Turn { tile: from, facing },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::ParseErrorKind::{Expected, NotAdjacent, UnknownTile};

    fn act(text: &str) -> Action {
        Ruleset::default().parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
    }

    #[test]
    fn notation() {
        let rules = Ruleset::default();
        let b = rules.board();
        let g5 = b.parse_tile("g5").unwrap();
        assert_eq!(
            act("g5-g6:NW"),
            Action::Step { from: g5, dir: Dir::new(4), facing: Facing::NW }
        );
        assert_eq!(act("g5:NE"), Action::Turn { tile: g5, facing: Facing::NE });
        for text in ["g5-g6:NW", "g5:NE", "a2-b3:SE", "e5-e4:S"] {
            assert_eq!(rules.show(&act(text)).to_string(), text);
        }
    }

    #[test]
    fn bad_actions() {
        let rules = Ruleset::default();
        let fails = |text: &str, at: usize, kind| {
            assert_eq!(rules.parse::<Action>(text), Err(ParseError { at, kind }), "{text}");
        };
        fails("g5-g7:N", 3, NotAdjacent);
        fails("g5-g6", 5, Expected(":"));
        fails("j5:N", 0, UnknownTile);
        fails("g5:X", 3, Expected("facing"));
        fails("g5:NE ", 3, Expected("facing"));
        fails("g5 :N", 2, Expected(":"));
        fails("", 0, UnknownTile);
    }

    #[test]
    fn indices() {
        let rules = Ruleset::default();
        let b = rules.board();
        for (text, index) in
            [("a2:NE", 211), ("a2-a3:N", 240), ("a2-b3:NW", 251), ("f2-g3:NW", 461), ("e5:S", 1263)]
        {
            assert_eq!(act(text).index(), index, "{text}");
            assert_eq!(Action::from_index(b, index), Some(act(text)));
        }
        assert!(Action::from_index(b, 2561).is_some());
        assert_eq!(Action::from_index(b, 2562), None);
        // Sparta's d8-d7:S, seen from Sparta's side, is Athens' f2-f3:N.
        assert_eq!(act("d8-d7:S").perspective_index(b, Side::Sparta), act("f2-f3:N").index());
        assert_eq!(act("f2-f3:N").index(), 450);
    }

    #[test]
    fn every_index_round_trips_at_every_radius() {
        for radius in 2..=crate::board::MAX_RADIUS {
            let rules = Ruleset::new(crate::ruleset::Params {
                radius,
                start_row: 1,
                pieces_per_side: 1,
                ..crate::ruleset::Params::default()
            })
            .unwrap();
            let b = rules.board();
            let total = u16::from(b.tile_count()) * PER_TILE;
            for i in 0..total {
                let a = Action::from_index(b, i).expect("in range");
                assert_eq!(a.index(), i);
                let on_board = !matches!(a, Action::Step { from, dir, .. } if b.neighbour(from, dir).is_none());
                if on_board {
                    let text = rules.show(&a).to_string();
                    assert_eq!(rules.parse::<Action>(&text), Ok(a), "{text}");
                }
            }
            assert_eq!(Action::from_index(b, total), None);
        }
    }

    #[test]
    fn symmetry_maps_indices_consistently() {
        let rules = Ruleset::default();
        let b = rules.board();
        for g in Sym::ALL {
            for i in 0..2562 {
                let a = Action::from_index(b, i).unwrap();
                assert_eq!(a.map(g, b).map(g.inverse(), b), a);
            }
        }
    }
}
