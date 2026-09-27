//! Actions (spec 3.6, 5.3, 10.2): a step, a two-tile step or a turn in place, their notation and their
//! indices.

use core::fmt;

use crate::board::{Board, Tile};
use crate::cursor::Cursor;
use crate::hex::{Bearing, Dir, Facing, Group};
use crate::notation::{Notation, ParseError, ParseErrorKind};
use crate::ruleset::Ruleset;
use crate::state::{Kind, MAX_PIECES, Phase, Piece, Side, State};
use crate::symmetry::{Sym, Symmetric};

/// What a side does on its turn. In notation (spec 5.3) a step reads `from-to:facing`, a two-tile step
/// the same with the tile two away, and a turn in place `tile:facing`.
///
/// ```
/// use phalanx_core::{Action, Facing, Ruleset};
///
/// let rules = Ruleset::default();
/// let step: Action = rules.parse("g5-g6:NW").unwrap();
/// assert_eq!(step.facing(), Facing::NW);
/// assert_eq!(rules.show(&step).to_string(), "g5-g6:NW");
/// ```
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
    /// Take two steps without stopping, from `from` to the tile two away at `bearing`, then face
    /// `facing`: a two-tile step (spec 3.6).
    Stride {
        /// Where the piece starts.
        from: Tile,
        /// Where it ends, two tiles away.
        bearing: Bearing,
        /// The facing on the new tile.
        facing: Facing,
    },
}

/// Actions per tile in the index space: 19 slots (a turn, a step in one of 6 directions, or a two-tile
/// step to one of 12 bearings) × 6 facings.
const PER_TILE: u16 = 114;

impl Action {
    /// The tile of the acting piece.
    pub const fn piece(self) -> Tile {
        match self {
            Action::Turn { tile, .. }
            | Action::Step { from: tile, .. }
            | Action::Stride { from: tile, .. } => tile,
        }
    }

    /// The facing after the action.
    pub const fn facing(self) -> Facing {
        match self {
            Action::Turn { facing, .. }
            | Action::Step { facing, .. }
            | Action::Stride { facing, .. } => facing,
        }
    }

    /// The tile the piece ends on: its own for a turn in place, or the tile it steps to, if that is on
    /// `board`.
    pub fn to(self, board: &Board) -> Option<Tile> {
        match self {
            Action::Turn { tile, .. } => board.contains(tile).then_some(tile),
            Action::Step { from, dir, .. } => board.neighbour(from, dir),
            Action::Stride { from, bearing, .. } => board.two_away(from, bearing),
        }
    }

    /// The absolute index (spec 10.2): `tile × 114 + slot × 6 + facing`, where slot 0 is a turn, `1 + k`
    /// a step in direction `k`, and `7 + b` a two-tile step to bearing `b`.
    pub const fn index(self) -> u16 {
        let (tile, slot, facing) = match self {
            Action::Turn { tile, facing } => (tile, 0, facing),
            Action::Step { from, dir, facing } => (from, 1 + dir.index(), facing),
            Action::Stride { from, bearing, facing } => (from, 7 + bearing.index(), facing),
        };
        tile.index() as u16 * PER_TILE + slot as u16 * 6 + facing.index() as u16
    }

    /// The action with absolute index `index` on `board`, if the index is in range. The action need not
    /// be legal in any position.
    pub fn from_index(board: &Board, index: u16) -> Option<Action> {
        let tile = board.tile_at(u8::try_from(index / PER_TILE).ok()?)?;
        let facing = Facing::new(u8::try_from(index % 6).ok()?);
        let slot = u8::try_from((index % PER_TILE) / 6).ok()?;
        Some(match slot {
            0 => Action::Turn { tile, facing },
            1..=6 => Action::Step { from: tile, dir: Dir::new(slot - 1), facing },
            _ => Action::Stride { from: tile, bearing: Bearing::new(slot - 7), facing },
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
            Action::Stride { from, bearing, facing } => Action::Stride {
                from: from.map(g, board),
                bearing: g.bearing(bearing),
                facing: g.facing(facing),
            },
        }
    }
}

impl Notation for Action {
    fn write(&self, rules: &Ruleset, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let board = rules.board();
        match *self {
            Action::Turn { tile, facing } => write!(out, "{}:{}", board.name(tile), facing.code()),
            Action::Step { from, facing, .. } | Action::Stride { from, facing, .. } => {
                match self.to(board) {
                    Some(to) => {
                        write!(out, "{}-{}:{}", board.name(from), board.name(to), facing.code())
                    }
                    None => write!(out, "{}-?:{}", board.name(from), facing.code()),
                }
            }
        }
    }

    fn parse(rules: &Ruleset, text: &str) -> Result<Action, ParseError> {
        use ParseErrorKind::{Expected, OutOfReach, UnknownTile};
        let board = rules.board();
        let mut c = Cursor::new(text);
        let (from, used) = board.parse_tile_prefix(c.rest()).ok_or(c.error(UnknownTile))?;
        c.advance(used);
        let reach = if c.eat(b'-') {
            let to_at = c.at();
            let (to, used) = board.parse_tile_prefix(c.rest()).ok_or(c.error(UnknownTile))?;
            c.advance(used);
            let one = Dir::ALL.into_iter().find(|&d| board.neighbour(from, d) == Some(to));
            let two = Bearing::ALL.into_iter().find(|&b| board.two_away(from, b) == Some(to));
            match (one, two) {
                (Some(dir), _) => Reach::One(dir),
                (None, Some(bearing)) => Reach::Two(bearing),
                (None, None) => return Err(Cursor::error_at(to_at, OutOfReach)),
            }
        } else {
            Reach::Here
        };
        c.expect(b':', ":")?;
        let code = core::str::from_utf8(c.rest()).unwrap_or("");
        let facing = Facing::from_code(code).ok_or(c.error(Expected("facing")))?;
        Ok(match reach {
            Reach::Here => Action::Turn { tile: from, facing },
            Reach::One(dir) => Action::Step { from, dir, facing },
            Reach::Two(bearing) => Action::Stride { from, bearing, facing },
        })
    }
}

/// Where a parsed action takes its piece: nowhere, or to the tile named after the dash, one or two away.
enum Reach {
    Here,
    One(Dir),
    Two(Bearing),
}

/// A hoplite's candidate actions for each facing, in increasing index order: the five turns (slot 0),
/// then steps into its side and front tiles (slot `1 + k`, in increasing direction `k`), each with its
/// four legal facings. A hoplite never steps into a rear tile.
const HOPLITE: [[(u8, Facing); 21]; 6] = {
    let mut table = [[(0, Facing::N); 21]; 6];
    let mut f = 0;
    while f < 6 {
        let mut n = 0;
        let mut g = 0;
        while g < 6 {
            if g != f {
                table[f as usize][n] = (0, Facing::new(g));
                n += 1;
            }
            g += 1;
        }
        let mut k = 0;
        while k < 6 {
            if !matches!(Facing::new(f).slot_of(Dir::new(k)).group(), Group::Rear) {
                let facings = Dir::new(k).step_facings();
                let mut j = 0;
                while j < 4 {
                    table[f as usize][n] = (1 + k, facings[j]);
                    n += 1;
                    j += 1;
                }
            }
            k += 1;
        }
        f += 1;
    }
    table
};

/// A hoplite's two-tile steps for each facing (spec 3.6), in increasing index order: each bearing it can
/// reach, each facing it may end with there, and the first steps of the paths that allow that facing.
/// Both steps go into front or side tiles as the piece faced when it set off, so the paths to bearing `b`
/// step in directions `b / 2` and `b / 2` rounded up, in either order, and each ends facing as after its
/// second step. From every facing that makes 31: four facings for each of four straight bearings, and
/// five for each of the three between.
const STRIDES: [[TwoStep; 31]; 6] = {
    let empty = TwoStep { bearing: Bearing::new(0), facing: Facing::N, via: [None, None] };
    let mut table = [[empty; 31]; 6];
    let mut f = 0;
    while f < 6 {
        let mut n = 0;
        let mut b: u8 = 0;
        while b < 12 {
            let (low, high) = (b / 2, b.div_ceil(2));
            if ahead(f, low) && ahead(f, high) {
                let mut g = 0;
                while g < 6 {
                    // Stepping `low` first ends with a step `high`, and the other way round ends with
                    // `low`; a straight bearing has the one path.
                    let first = if faces_after(high, g) { Some(Dir::new(low)) } else { None };
                    let second = if low != high && faces_after(low, g) {
                        Some(Dir::new(high))
                    } else {
                        None
                    };
                    if first.is_some() || second.is_some() {
                        let (bearing, facing) = (Bearing::new(b), Facing::new(g));
                        table[f as usize][n] = TwoStep { bearing, facing, via: [first, second] };
                        n += 1;
                    }
                    g += 1;
                }
            }
            b += 1;
        }
        assert!(n == 31, "every facing has 31 two-tile steps");
        f += 1;
    }
    table
};

/// A two-tile step that a facing allows: the bearing it goes to, a facing it may end with there, and
/// the first steps of the paths that allow that facing.
#[derive(Clone, Copy)]
struct TwoStep {
    bearing: Bearing,
    facing: Facing,
    via: [Option<Dir>; 2],
}

/// Whether direction `k` leads into a front or side tile of a piece facing `f`.
const fn ahead(f: u8, k: u8) -> bool {
    !matches!(Facing::new(f).slot_of(Dir::new(k)).group(), Group::Rear)
}

/// Whether a piece may face `g` after a step in direction `k`: not with the tile it came from in front.
const fn faces_after(k: u8, g: u8) -> bool {
    (g + 6 - k % 6) % 6 < 4
}

/// Whether one of `via`, the first steps of a two-tile step's paths from `from`, leads to an empty tile
/// on the board: that path's tile between is clear. The tile the step ends on is checked on its own.
fn clear(board: &Board, from: Tile, via: [Option<Dir>; 2], empty: impl Fn(Tile) -> bool) -> bool {
    via.into_iter().flatten().any(|d| board.neighbour(from, d).is_some_and(&empty))
}

impl Ruleset {
    /// Whether the piece may take a two-tile step (spec 3.6): it has not stepped, and the ruleset lets
    /// its kind's first step cover two tiles.
    fn may_stride(&self, piece: Piece) -> bool {
        let reach = match piece.kind {
            Kind::Hoplite => self.params().hoplite.first_step,
        };
        !piece.stepped && reach >= 2
    }
}

/// The legal actions of a position in increasing absolute index, computed lazily without allocating.
/// Empty unless the position awaits an action.
pub struct LegalActions<'a> {
    rules: &'a Ruleset,
    state: &'a State,
    piece: usize,
    candidate: usize,
    /// The current piece's next two-tile step to look at, once its turns and steps are done.
    stride: usize,
    /// The step slot whose destination the current piece found empty, so that the direction's other
    /// facings need no second look. The table lists a direction's facings together; 0 is no slot.
    open: u8,
    /// Every occupied tile, one bit each by tile index, so that a destination costs one lookup.
    occupied: [u64; 4],
}

impl LegalActions<'_> {
    fn is_empty(&self, t: Tile) -> bool {
        free(&self.occupied, t)
    }
}

impl Iterator for LegalActions<'_> {
    type Item = Action;

    fn next(&mut self) -> Option<Action> {
        if self.state.phase() != Phase::Move {
            return None;
        }
        let board = self.rules.board();
        let army = self.state.pieces(self.state.to_act());
        while let Some(piece) = army.get(self.piece) {
            let table = match piece.kind {
                Kind::Hoplite => &HOPLITE[usize::from(piece.facing.index())],
            };
            while let Some(&(slot, facing)) = table.get(self.candidate) {
                self.candidate += 1;
                if slot == 0 {
                    return Some(Action::Turn { tile: piece.tile, facing });
                }
                let dir = Dir::new(slot - 1);
                if slot == self.open
                    || board.neighbour(piece.tile, dir).is_some_and(|to| self.is_empty(to))
                {
                    self.open = slot;
                    return Some(Action::Step { from: piece.tile, dir, facing });
                }
                // Blocked: so are the direction's other facings.
                while table.get(self.candidate).is_some_and(|&(s, _)| s == slot) {
                    self.candidate += 1;
                }
            }
            if self.rules.may_stride(*piece) {
                let strides = match piece.kind {
                    Kind::Hoplite => &STRIDES[usize::from(piece.facing.index())],
                };
                while let Some(&TwoStep { bearing, facing, via }) = strides.get(self.stride) {
                    self.stride += 1;
                    let empty = |t| self.is_empty(t);
                    if board.two_away(piece.tile, bearing).is_some_and(empty)
                        && clear(board, piece.tile, via, empty)
                    {
                        return Some(Action::Stride { from: piece.tile, bearing, facing });
                    }
                }
            }
            self.piece += 1;
            self.candidate = 0;
            self.stride = 0;
            self.open = 0;
        }
        None
    }
}

impl Ruleset {
    /// The legal actions of `state` (spec 3.6), in increasing absolute index.
    pub fn legal_actions<'a>(&'a self, state: &'a State) -> LegalActions<'a> {
        let occupied = occupied(state);
        LegalActions { rules: self, state, piece: 0, candidate: 0, stride: 0, open: 0, occupied }
    }

    /// A uniformly random legal action of `state` (spec 3.6), found without listing them all, or `None`
    /// unless it awaits an action. `below(n)` must return a uniform draw below `n`.
    ///
    /// Each piece of the side to act offers its table's candidates: its 21 turns and steps, and its 31
    /// two-tile steps while it may take one. Every legal action is exactly one candidate, so drawing a
    /// candidate uniformly, and drawing again while the candidate is illegal, gives every legal action
    /// the same chance. A piece may always turn in place, so at least one draw in eleven succeeds, and
    /// in play about one in two.
    pub fn random_action(
        &self,
        state: &State,
        mut below: impl FnMut(u32) -> u32,
    ) -> Option<Action> {
        if state.phase() != Phase::Move {
            return None;
        }
        let army = state.pieces(state.to_act());
        let occupied = occupied(state);
        // Where each piece's candidates end, counting on from the previous piece's.
        let mut ends = [0u32; MAX_PIECES];
        let mut total = 0;
        for (end, &piece) in ends.iter_mut().zip(army) {
            let (table, strides) = self.candidates(piece);
            total += u32::try_from(table.len() + strides.len()).unwrap_or(0);
            *end = total;
        }
        if total == 0 {
            return None;
        }
        loop {
            let draw = below(total);
            let Some(i) = ends.iter().position(|&end| draw < end) else { continue };
            let first = i.checked_sub(1).and_then(|k| ends.get(k)).copied().unwrap_or(0);
            if let Some(action) =
                army.get(i).and_then(|&piece| self.candidate(&occupied, piece, draw - first))
            {
                return Some(action);
            }
        }
    }

    /// A piece's candidates for `random_action`, in increasing index: its table's turns and steps, then
    /// its two-tile steps while it may take one.
    fn candidates(&self, piece: Piece) -> (&'static [(u8, Facing)], &'static [TwoStep]) {
        let facing = usize::from(piece.facing.index());
        match piece.kind {
            Kind::Hoplite => {
                let strides: &[TwoStep] =
                    if self.may_stride(piece) { &STRIDES[facing] } else { &[] };
                (&HOPLITE[facing], strides)
            }
        }
    }

    /// The piece's candidate `j`, if it is legal: a turn always is, a step needs an empty tile, and a
    /// two-tile step an empty tile two away with a clear tile between, as `legal_actions` finds them.
    fn candidate(&self, occupied: &[u64; 4], piece: Piece, j: u32) -> Option<Action> {
        let board = self.board();
        let (table, strides) = self.candidates(piece);
        let j = usize::try_from(j).ok()?;
        if let Some(&(slot, facing)) = table.get(j) {
            if slot == 0 {
                return Some(Action::Turn { tile: piece.tile, facing });
            }
            let dir = Dir::new(slot - 1);
            let open = board.neighbour(piece.tile, dir).is_some_and(|to| free(occupied, to));
            return open.then_some(Action::Step { from: piece.tile, dir, facing });
        }
        let &TwoStep { bearing, facing, via } = strides.get(j - table.len())?;
        let empty = |t| free(occupied, t);
        let open = board.two_away(piece.tile, bearing).is_some_and(empty)
            && clear(board, piece.tile, via, empty);
        open.then_some(Action::Stride { from: piece.tile, bearing, facing })
    }
}

/// Every occupied tile of `state`, one bit each by tile index.
fn occupied(state: &State) -> [u64; 4] {
    let mut occupied = [0u64; 4];
    for p in state.pieces(Side::Athens).iter().chain(state.pieces(Side::Sparta)) {
        let i = p.tile.index();
        if let Some(word) = occupied.get_mut(usize::from(i / 64)) {
            *word |= 1 << (i % 64);
        }
    }
    occupied
}

/// Whether no piece stands on `t`, by the bits of `occupied`.
fn free(occupied: &[u64; 4], t: Tile) -> bool {
    let i = t.index();
    occupied.get(usize::from(i / 64)).is_some_and(|word| word & (1 << (i % 64)) == 0)
}

#[cfg(test)]
mod legal_tests {
    use super::*;

    fn listed(rules: &Ruleset, ppn: &str) -> Vec<String> {
        let state: State = rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"));
        rules.legal_actions(&state).map(|a| rules.show(&a).to_string()).collect()
    }

    #[test]
    fn the_start_has_221_actions_in_index_order() {
        // The five in the back row can only turn, 5 ways each. Each of the six in front has 13 actions of
        // one tile, and two-tile steps through its front tiles: 17 at either end of the row, 21 inside it.
        let rules = Ruleset::default();
        let s = rules.initial();
        let actions: Vec<Action> = rules.legal_actions(&s).collect();
        assert_eq!(actions.len(), 221);
        let names = |r: core::ops::Range<usize>| -> Vec<String> {
            actions[r].iter().map(|a| rules.show(a).to_string()).collect()
        };
        assert_eq!(names(0..5).join(" "), "a1:NE a1:SE a1:S a1:SW a1:NW");
        let indices: Vec<u16> = actions[..5].iter().map(|a| a.index()).collect();
        assert_eq!(indices, [1, 2, 3, 4, 5]);
        assert_eq!(
            names(25..55).join(" "),
            "a2:NE a2:SE a2:S a2:SW a2:NW a2-a3:N a2-a3:NE a2-a3:SW a2-a3:NW a2-b3:N a2-b3:NE a2-b3:SE a2-b3:NW \
             a2-a4:N a2-a4:NE a2-a4:SW a2-a4:NW a2-b4:N a2-b4:NE a2-b4:SE a2-b4:SW a2-b4:NW \
             a2-c4:N a2-c4:NE a2-c4:SE a2-c4:NW a2-c3:N a2-c3:NE a2-c3:SE a2-c3:S"
        );
        let indices: Vec<u16> = actions[25..55].iter().map(|a| a.index()).collect();
        assert_eq!(
            indices,
            [
                571, 572, 573, 574, 575, 600, 601, 604, 605, 606, 607, 608, 611, 660, 661, 664,
                665, 666, 667, 668, 670, 671, 672, 673, 674, 677, 678, 679, 680, 681
            ]
        );
        assert_eq!((names(220..221).join(""), actions[220].index()), ("f2-h4:NW".into(), 1247));
        let b = rules.board();
        let per =
            |name: &str| actions.iter().filter(|a| Some(a.piece()) == b.parse_tile(name)).count();
        let front: Vec<usize> = ["a2", "b2", "c2", "d2", "e2", "f2"].into_iter().map(per).collect();
        assert_eq!(front, [30, 34, 34, 34, 34, 30]);
        assert!(actions.windows(2).all(|w| w[0].index() < w[1].index()));
    }

    /// The two-tile steps of a position, in index order.
    fn strides(rules: &Ruleset, ppn: &str) -> Vec<String> {
        let state: State = rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"));
        rules
            .legal_actions(&state)
            .filter(|a| matches!(a, Action::Stride { .. }))
            .map(|a| rules.show(&a).to_string())
            .collect()
    }

    #[test]
    fn two_tile_steps_follow_the_clear_paths() {
        // Spec 3.6: a piece on e3 facing N that has not stepped, with Sparta's only piece far off.
        let rules = Ruleset::default();
        let alone = "A M 11 0-0 AHe3N4* SHe8S4";
        assert_eq!(
            strides(&rules, alone).join(" "),
            "e3-g3:N e3-g3:NE e3-g3:SE e3-g3:S e3-c3:N e3-c3:S e3-c3:SW e3-c3:NW \
             e3-d4:N e3-d4:NE e3-d4:S e3-d4:SW e3-d4:NW e3-e5:N e3-e5:NE e3-e5:SW e3-e5:NW \
             e3-f5:N e3-f5:NE e3-f5:SE e3-f5:SW e3-f5:NW e3-g5:N e3-g5:NE e3-g5:SE e3-g5:NW \
             e3-g4:N e3-g4:NE e3-g4:SE e3-g4:S e3-g4:NW"
        );
        assert_eq!(listed(&rules, alone).len(), 52, "21 actions of one tile, and 31 of two");
        // A friend on e4 shuts every path through it: e5 is out of reach, and f5 and d4 keep only the
        // facings of their paths through f4 and d3.
        assert_eq!(
            strides(&rules, "A M 11 0-0 AHe3N4* AHe4N4 SHe8S4").join(" "),
            "e3-g3:N e3-g3:NE e3-g3:SE e3-g3:S e3-c3:N e3-c3:S e3-c3:SW e3-c3:NW \
             e3-d4:N e3-d4:NE e3-d4:SW e3-d4:NW e3-f5:N e3-f5:NE e3-f5:SW e3-f5:NW \
             e3-g5:N e3-g5:NE e3-g5:SE e3-g5:NW e3-g4:N e3-g4:NE e3-g4:SE e3-g4:S e3-g4:NW"
        );
        // An enemy shuts its paths too: on f4, it closes g5, f5 facing SW and g4 facing S.
        assert_eq!(
            strides(&rules, "A M 11 0-0 AHe3N4* SHf4S4").join(" "),
            "e3-g3:N e3-g3:NE e3-g3:SE e3-g3:S e3-c3:N e3-c3:S e3-c3:SW e3-c3:NW \
             e3-d4:N e3-d4:NE e3-d4:S e3-d4:SW e3-d4:NW e3-e5:N e3-e5:NE e3-e5:SW e3-e5:NW \
             e3-f5:N e3-f5:NE e3-f5:SE e3-f5:NW e3-g4:N e3-g4:NE e3-g4:SE e3-g4:NW"
        );
        assert_eq!(strides(&rules, "A M 11 0-0 AHe3N4* AHe5N4 SHe8S4").len(), 27, "e5 is taken");
        assert!(strides(&rules, "A M 11 0-0 AHe3N4 SHe8S4").is_empty(), "e3 has stepped");
        let base = crate::ruleset::Params::default();
        let single = Ruleset::new(crate::ruleset::Params {
            hoplite: crate::ruleset::KindStats { first_step: 1, ..base.hoplite },
            ..base
        })
        .unwrap();
        assert!(strides(&single, alone).is_empty(), "a first step of one tile");
    }

    /// The table of two-tile steps is exactly what a search over every pair of steps finds (spec 3.6):
    /// both into front or side tiles as the piece faced, ending two tiles away, with the facings its
    /// second step allows, keyed by bearing and facing to the directions of the first steps.
    #[test]
    fn the_two_tile_table_is_every_pair_of_steps() {
        use std::collections::{BTreeMap, BTreeSet};
        for f in Facing::ALL {
            let forward = |k: Dir| f.slot_of(k).group() != Group::Rear;
            let mut found: BTreeMap<(u8, u8), BTreeSet<u8>> = BTreeMap::new();
            for (first, second) in Dir::ALL.into_iter().flat_map(|a| Dir::ALL.map(|b| (a, b))) {
                let ((q1, r1), (q2, r2)) = (first.delta(), second.delta());
                let two_away = Bearing::ALL.into_iter().find(|b| b.delta() == (q1 + q2, r1 + r2));
                if let (true, true, Some(b)) = (forward(first), forward(second), two_away) {
                    for g in second.step_facings() {
                        found.entry((b.index(), g.index())).or_default().insert(first.index());
                    }
                }
            }
            let table: BTreeMap<(u8, u8), BTreeSet<u8>> = STRIDES[usize::from(f.index())]
                .iter()
                .map(|x| {
                    let via = x.via.iter().flatten().map(|d| d.index()).collect();
                    ((x.bearing.index(), x.facing.index()), via)
                })
                .collect();
            assert_eq!(table, found, "{f:?}");
            let order: Vec<(u8, u8)> = STRIDES[usize::from(f.index())]
                .iter()
                .map(|x| (x.bearing.index(), x.facing.index()))
                .collect();
            assert!(order.windows(2).all(|w| w[0] < w[1]), "{f:?}: in index order");
        }
    }

    #[test]
    fn every_facing_reaches_the_seven_tiles_ahead_and_may_keep_its_facing() {
        let rules = Ruleset::default();
        let b = rules.board();
        for f in Facing::ALL {
            let ppn = format!("A M 11 0-0 AHe5{}4* SHa1N4", f.code());
            let state: State = rules.parse(&ppn).unwrap();
            let strides: Vec<Action> = rules
                .legal_actions(&state)
                .filter(|a| matches!(a, Action::Stride { .. }))
                .collect();
            assert_eq!(strides.len(), 31, "{ppn}");
            let mut bearings: Vec<u8> = strides
                .iter()
                .filter_map(|a| match a {
                    Action::Stride { bearing, .. } => Some(bearing.index()),
                    _ => None,
                })
                .collect();
            bearings.dedup();
            let mut ahead: Vec<u8> = (0..7).map(|i| (2 * f.index() + 6 + i) % 12).collect();
            ahead.sort_unstable();
            assert_eq!(bearings, ahead, "{ppn}: ahead of it or level with it");
            for a in &strides {
                assert!(
                    strides.iter().any(|x| x.to(b) == a.to(b) && x.facing() == f),
                    "{ppn}: it may keep its facing on {:?}",
                    a.to(b)
                );
            }
        }
    }

    #[test]
    fn the_worked_example_position() {
        let rules = Ruleset::default();
        let all = listed(
            &rules,
            "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3",
        );
        assert_eq!(all.len(), 98);
        let per = |tile: &str| all.iter().filter(|a| a.starts_with(tile)).count();
        assert_eq!(
            [per("b3"), per("f3"), per("c4"), per("d4"), per("e4"), per("g5")],
            [17, 21, 17, 9, 13, 21]
        );
        let g5: Vec<&str> =
            all.iter().filter(|a| a.starts_with("g5")).map(String::as_str).collect();
        assert_eq!(
            g5.join(" "),
            "g5:NE g5:SE g5:S g5:SW g5:NW g5-h5:N g5-h5:NE g5-h5:SE g5-h5:S g5-f5:N g5-f5:S g5-f5:SW g5-f5:NW \
             g5-g6:N g5-g6:NE g5-g6:SW g5-g6:NW g5-h6:N g5-h6:NE g5-h6:SE g5-h6:NW"
        );
    }

    #[test]
    fn the_board_edge_blocks_steps() {
        let rules = Ruleset::default();
        assert_eq!(
            listed(&rules, "A M 1 0-0 AHa5N4 SHi5S4").join(" "),
            "a5:NE a5:SE a5:S a5:SW a5:NW a5-b5:N a5-b5:NE a5-b5:SE a5-b5:S a5-b6:N a5-b6:NE a5-b6:SE a5-b6:NW"
        );
    }

    #[test]
    fn only_the_move_phase_has_actions() {
        let rules = Ruleset::default();
        let combat = "A C 1 0-0 AHa2N4 AHb2N4 AHd2N4 AHe2N4 AHf2N4 AHc3N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4";
        assert!(listed(&rules, combat).is_empty());
        assert!(listed(&rules, "A E 11 5-0 AHe5N4 SHi9S4 = A centre").is_empty());
        assert!(listed(&rules, "A E 7 0-0 = D annihilation").is_empty());
    }
}

#[cfg(test)]
mod random_tests {
    use super::*;
    use crate::list::List;

    /// The action `random_action` finds in `state` when `below` returns `draws` in turn, in notation, and
    /// each count it drew below.
    fn drawn(rules: &Ruleset, state: &State, draws: &[u32]) -> (Option<String>, Vec<u32>) {
        let (mut script, mut counts) = (draws.iter(), Vec::new());
        let action = rules.random_action(state, |n| {
            counts.push(n);
            *script.next().expect("a scripted draw")
        });
        (action.map(|a| rules.show(&a).to_string()), counts)
    }

    fn at(rules: &Ruleset, ppn: &str) -> State {
        rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"))
    }

    #[test]
    fn a_legal_candidate_is_the_action() {
        // At the start each of Athens' eleven pieces offers 52 candidates, in tile order: a1 has 0 to
        // 51, and e2, the tenth, 468 to 519. Draw 505 is e2's candidate 37, its two-tile step 16: two
        // steps NW through the empty e3 to the empty e4, ending facing NW.
        let rules = Ruleset::default();
        assert_eq!(drawn(&rules, &rules.initial(), &[505]), (Some("e2-e4:NW".into()), vec![572]));
    }

    #[test]
    fn an_illegal_candidate_is_drawn_again() {
        let rules = Ruleset::default();
        let start = rules.initial();
        // Draw 30 is a1's two-tile step 9, W then NW, off the board.
        assert_eq!(drawn(&rules, &start, &[30, 505]), (Some("e2-e4:NW".into()), vec![572, 572]));
        // Draw 5 is a1's step E into b1, which is taken; draw 0 is a1's first turn, to NE.
        assert_eq!(drawn(&rules, &start, &[5, 0]), (Some("a1:NE".into()), vec![572, 572]));
    }

    #[test]
    fn a_piece_that_has_stepped_offers_only_its_turns_and_steps() {
        // Sparta's h8 and i8 have stepped, so they offer 21 candidates each, and 30 of the 42 are legal:
        // h8 cannot step E onto i8, nor i8 step E off the board or W onto h8. Draw 28 is i8's candidate
        // 7, the step E; draw 31 is its candidate 10, the step SE to i7, ending facing SE.
        let rules = Ruleset::default();
        let s = at(&rules, "S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4");
        assert_eq!(rules.legal_actions(&s).count(), 30);
        assert_eq!(drawn(&rules, &s, &[28, 31]), (Some("i8-i7:SE".into()), vec![42, 42]));
        // A lone piece offers its 21 turns and steps, and its 31 two-tile steps until it has stepped.
        let fresh = at(&rules, "A M 11 0-0 AHe3N4* SHe8S4");
        assert_eq!(drawn(&rules, &fresh, &[51]), (Some("e3-g4:NW".into()), vec![52]));
        let stepped = at(&rules, "A M 11 0-0 AHe3N4 SHe8S4");
        assert_eq!(drawn(&rules, &stepped, &[20]), (Some("e3-f4:NW".into()), vec![21]));
    }

    #[test]
    fn a_side_without_pieces_draws_nothing() {
        // Neither the rules nor the parser make such a position, but the sampler must not draw below 0.
        let rules = Ruleset::default();
        let mut s = at(&rules, "A M 11 0-0 AHe3N4 SHe8S4");
        s.armies[Side::Athens.index()] = List::new();
        assert_eq!(drawn(&rules, &s, &[]), (None, vec![]));
    }

    #[test]
    fn nothing_is_drawn_outside_the_move_phase() {
        let rules = Ruleset::default();
        for ppn in ["A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1", "A E 7 0-0 AHe6S4 = A annihilation"] {
            assert_eq!(drawn(&rules, &at(&rules, ppn), &[]), (None, vec![]), "{ppn}");
        }
    }
}

/// Why an action was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionError {
    /// The position does not await an action.
    WrongPhase,
    /// The side to act has no piece on the action's tile.
    NoPiece,
    /// Not a step into an empty front or side tile on the board.
    IllegalStep,
    /// A facing the rules do not allow here.
    IllegalFacing,
}

impl Ruleset {
    /// Plays `action` for the side to act (spec 3.6) and returns the position with its combat pending.
    ///
    /// # Errors
    /// Why the action is not legal in `state`.
    pub fn apply_action(&self, state: &State, action: Action) -> Result<State, ActionError> {
        if state.phase() != Phase::Move {
            return Err(ActionError::WrongPhase);
        }
        let side = state.to_act();
        let army = state.pieces(side);
        let i = army
            .binary_search_by_key(&action.piece(), |p| p.tile)
            .map_err(|_| ActionError::NoPiece)?;
        let piece = army[i];
        let to = action.to(self.board()).ok_or(ActionError::IllegalStep)?;
        if to != piece.tile && state.piece_at(to).is_some() {
            return Err(ActionError::IllegalStep);
        }
        // The facings the action may end with, one bit each; none when the piece cannot make it.
        let one_tile = |slot: u8| {
            let table = match piece.kind {
                Kind::Hoplite => &HOPLITE[usize::from(piece.facing.index())],
            };
            table.iter().filter(|(s, _)| *s == slot).fold(0u8, |bits, (_, f)| bits | 1 << f.index())
        };
        let facings = match action {
            Action::Turn { .. } => one_tile(0),
            Action::Step { dir, .. } => one_tile(1 + dir.index()),
            Action::Stride { bearing, .. } if self.may_stride(piece) => {
                let strides = match piece.kind {
                    Kind::Hoplite => &STRIDES[usize::from(piece.facing.index())],
                };
                let empty = |t| state.piece_at(t).is_none();
                strides
                    .iter()
                    .filter(|x| {
                        x.bearing == bearing && clear(self.board(), piece.tile, x.via, empty)
                    })
                    .fold(0u8, |bits, x| bits | 1 << x.facing.index())
            }
            Action::Stride { .. } => 0,
        };
        if facings == 0 {
            return Err(ActionError::IllegalStep);
        }
        if facings & 1 << action.facing().index() == 0 {
            return Err(ActionError::IllegalFacing);
        }
        let mut next = *state;
        let army = next.armies[side.index()].as_mut_slice();
        // A step uses up the piece's two-tile step; a turn in place does not (spec 3.6).
        let stepped = piece.stepped || to != piece.tile;
        army[i] = Piece { tile: to, facing: action.facing(), stepped, ..piece };
        army.sort_unstable_by_key(|p| p.tile);
        next.phase = Phase::Combat;
        Ok(next)
    }
}

#[cfg(test)]
mod apply_tests {
    use super::*;

    /// v1's start, six a side: a position the apply tests only need to be legal.
    const SIX: &str = "A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4";
    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    fn apply(ppn: &str, action: &str) -> Result<String, ActionError> {
        let rules = Ruleset::default();
        let state: State = rules.parse(ppn).expect("position");
        let action: Action = rules.parse(action).expect("action");
        rules.apply_action(&state, action).map(|s| rules.show(&s).to_string())
    }

    #[test]
    fn a_step_and_a_turn() {
        assert_eq!(
            apply(SIX, "c2-c3:N").as_deref(),
            Ok(
                "A C 1 0-0 AHa2N4 AHb2N4 AHd2N4 AHe2N4 AHf2N4 AHc3N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4"
            )
        );
        assert_eq!(
            apply(SIX, "a2:NE").as_deref(),
            Ok(
                "A C 1 0-0 AHa2NE4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4"
            )
        );
        assert_eq!(
            apply(Q39, "g5-h5:SE").as_deref(),
            Ok(
                "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHh5SE4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3"
            ),
            "a side step"
        );
        assert_eq!(
            apply(Q39, "g5-g6:NW").as_deref(),
            Ok(
                "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3"
            )
        );
        assert_eq!(
            apply(Q39, "e4-f4:N").as_deref(),
            Ok(
                "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHf4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3"
            ),
            "stepping away from an adjacent enemy: there is no zone of control"
        );
    }

    #[test]
    fn a_step_marks_the_piece_as_stepped_and_a_turn_does_not() {
        let fresh = "A M 1 0-0 AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4*";
        assert_eq!(
            apply(fresh, "c2-c3:N").as_deref(),
            Ok(
                "A C 1 0-0 AHa2N4* AHb2N4* AHd2N4* AHe2N4* AHf2N4* AHc3N4 SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4*"
            )
        );
        assert_eq!(
            apply(fresh, "a2:NE").as_deref(),
            Ok(
                "A C 1 0-0 AHa2NE4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4*"
            )
        );
    }

    #[test]
    fn a_two_tile_step() {
        assert_eq!(
            apply("A M 11 0-0 AHe3N4* SHe8S4", "e3-f5:NE").as_deref(),
            Ok("A C 11 0-0 AHf5NE4 SHe8S4"),
            "the piece has stepped"
        );
        let rules = Ruleset::default();
        let start = rules.show(&rules.initial()).to_string();
        assert_eq!(
            apply(&start, "c2-d4:N").as_deref(),
            Ok(
                "A C 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHd2N4* AHe2N4* \
                 AHf2N4* AHd4N4 SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* \
                 SHg9S4* SHh9S4* SHi9S4*"
            )
        );
    }

    #[test]
    fn two_tile_steps_the_rules_refuse() {
        use ActionError::{IllegalFacing, IllegalStep};
        let alone = "A M 11 0-0 AHe3N4* SHe8S4";
        let blocked = "A M 11 0-0 AHe3N4* AHe4N4 SHe8S4";
        assert_eq!(apply(blocked, "e3-e5:N"), Err(IllegalStep), "its only path runs through e4");
        assert_eq!(
            apply(blocked, "e3-d4:S"),
            Err(IllegalFacing),
            "only the path through e4 ends S"
        );
        assert!(apply(blocked, "e3-d4:N").is_ok(), "the path through d3 is clear");
        assert_eq!(apply(alone, "e3-f5:S"), Err(IllegalFacing), "no path ends facing back");
        assert_eq!(apply(alone, "e3-e1:N"), Err(IllegalStep), "e1 lies behind");
        assert_eq!(
            apply("A M 11 0-0 AHe3N4 SHe8S4", "e3-f5:N"),
            Err(IllegalStep),
            "e3 has stepped"
        );
        assert_eq!(
            apply("A M 11 0-0 AHe3N4* AHe5N4 SHe8S4", "e3-e5:N"),
            Err(IllegalStep),
            "e5 is taken"
        );
        let base = crate::ruleset::Params::default();
        let single = Ruleset::new(crate::ruleset::Params {
            hoplite: crate::ruleset::KindStats { first_step: 1, ..base.hoplite },
            ..base
        })
        .unwrap();
        let state: State = single.parse(alone).unwrap();
        assert_eq!(single.apply_action(&state, single.parse("e3-f5:N").unwrap()), Err(IllegalStep));
        let rules = Ruleset::default();
        let edge: State = rules.parse("A M 1 0-0 AHa1N4* SHi5S4").unwrap();
        let a1 = rules.board().parse_tile("a1").unwrap();
        let off = Action::Stride { from: a1, bearing: Bearing::new(2), facing: Facing::N };
        assert_eq!(rules.apply_action(&edge, off), Err(IllegalStep), "off the board");
    }

    #[test]
    fn refusals() {
        use ActionError::{IllegalFacing, IllegalStep, NoPiece, WrongPhase};
        let combat = "A C 1 0-0 AHa2N4 AHb2N4 AHd2N4 AHe2N4 AHf2N4 AHc3N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4";
        assert_eq!(apply(combat, "c3:NE"), Err(WrongPhase));
        assert_eq!(apply("A E 11 5-0 AHe5N4 SHi9S4 = A centre", "e5:S"), Err(WrongPhase));
        assert_eq!(apply(SIX, "a3-a4:N"), Err(NoPiece));
        assert_eq!(apply(SIX, "d8-d7:S"), Err(NoPiece), "Sparta's piece on Athens' turn");
        assert_eq!(apply(Q39, "b3-c4:N"), Err(IllegalStep), "c4 is occupied");
        assert_eq!(apply(SIX, "a2-a1:S"), Err(IllegalStep), "a1 is behind");
        assert_eq!(apply(SIX, "c2-d4:N"), Err(IllegalStep), "c2 has stepped: no two-tile step");
        assert_eq!(apply(SIX, "c2-c3:S"), Err(IllegalFacing));
        assert_eq!(
            apply(Q39, "g5-h5:NW"),
            Err(IllegalFacing),
            "facing back toward g5 after a side step"
        );
        assert_eq!(apply(SIX, "a2:N"), Err(IllegalFacing), "turning to the same facing");
        let rules = Ruleset::default();
        let edge: State = rules.parse("A M 1 0-0 AHa5N4 SHi5S4").unwrap();
        let a5 = rules.board().parse_tile("a5").unwrap();
        let off_board = Action::Step { from: a5, dir: Dir::new(4), facing: Facing::N };
        assert_eq!(rules.apply_action(&edge, off_board), Err(IllegalStep));
    }

    #[test]
    fn applies_exactly_the_legal_actions() {
        let rules = Ruleset::default();
        let b = rules.board();
        let start = rules.show(&rules.initial()).to_string();
        for ppn in [
            SIX,
            Q39,
            "A M 1 0-0 AHa5N4 SHi5S4",
            "S M 8 1-0 AHa2N4 AHb2N4 AHd2N4 AHe2N4 AHf2N4 AHe5SE4 SHh7S4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHi8N4",
            &start,
            "A M 11 0-0 AHe3N4* SHe8S4",
            "A M 11 0-0 AHe3N4* AHe4N4 SHe8S4",
            "S M 12 0-0 AHe3N4* SHf4S4*",
            "A M 1 0-0 AHa1N4* SHi5S4*",
        ] {
            let s: State = rules.parse(ppn).unwrap();
            let legal: std::collections::BTreeSet<u16> =
                rules.legal_actions(&s).map(Action::index).collect();
            for i in 0..61 * PER_TILE {
                let a = Action::from_index(b, i).unwrap();
                assert_eq!(
                    rules.apply_action(&s, a).is_ok(),
                    legal.contains(&i),
                    "{ppn}: {}",
                    rules.show(&a)
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::Bearing;
    use crate::notation::ParseErrorKind::{Expected, OutOfReach, UnknownTile};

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
        let e3 = b.parse_tile("e3").unwrap();
        assert_eq!(
            act("e3-f5:N"),
            Action::Stride { from: e3, bearing: Bearing::new(9), facing: Facing::N },
            "a two-tile step names the tile two away"
        );
        for text in [
            "g5-g6:NW", "g5:NE", "a2-b3:SE", "e5-e4:S", "e3-f5:N", "c2-d4:NW", "g5-g7:SW",
            "a1-c1:S",
        ] {
            assert_eq!(rules.show(&act(text)).to_string(), text);
        }
    }

    #[test]
    fn bad_actions() {
        let rules = Ruleset::default();
        let fails = |text: &str, at: usize, kind| {
            assert_eq!(rules.parse::<Action>(text), Err(ParseError { at, kind }), "{text}");
        };
        fails("g5-g8:N", 3, OutOfReach);
        fails("e3-e6:N", 3, OutOfReach);
        fails("g5-g5:N", 3, OutOfReach);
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
        for (text, index) in [
            ("a2:NE", 571),
            ("a2-a3:N", 600),
            ("a2-b3:NW", 611),
            ("f2-g3:NW", 1181),
            ("e5:S", 3423),
            ("a1-c1:N", 42),
            ("e3-f5:N", 1806),
            ("e3-c3:NW", 1793),
        ] {
            assert_eq!(act(text).index(), index, "{text}");
            assert_eq!(Action::from_index(b, index), Some(act(text)));
        }
        let i9 = b.parse_tile("i9").unwrap();
        assert_eq!(
            Action::from_index(b, 6953),
            Some(Action::Stride { from: i9, bearing: Bearing::new(11), facing: Facing::NW })
        );
        assert_eq!(Action::from_index(b, 6954), None);
        // Sparta's d8-d7:S, seen from Sparta's side, is Athens' f2-f3:N, and its e7-d5:S is e3-f5:N.
        assert_eq!(act("d8-d7:S").perspective_index(b, Side::Sparta), act("f2-f3:N").index());
        assert_eq!(act("f2-f3:N").perspective_index(b, Side::Athens), 1170);
        assert_eq!(act("f2-f3:N").index(), 1170);
        assert_eq!(act("e7-d5:S").perspective_index(b, Side::Sparta), 1806);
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
                if a.to(b).is_some() {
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
            for i in 0..61 * PER_TILE {
                let a = Action::from_index(b, i).unwrap();
                assert_eq!(a.map(g, b).map(g.inverse(), b), a);
            }
        }
        // The two-tile step e3-f5:N, a sixth of a turn round and in the mirror.
        assert_eq!(act("e3-f5:N").map(Sym::new(1, false), b), act("c3-e4:NE"));
        assert_eq!(act("e3-f5:N").map(Sym::MIRROR, b), act("c3-d5:N"));
    }

    #[test]
    fn where_each_action_ends() {
        let rules = Ruleset::default();
        let b = rules.board();
        let t = |name: &str| b.parse_tile(name);
        assert_eq!(act("g5:NE").to(b), t("g5"), "a turn stays put");
        assert_eq!(act("g5-g6:NW").to(b), t("g6"));
        assert_eq!(act("e3-f5:N").to(b), t("f5"));
        let a1 = t("a1").unwrap();
        let (n, s) = (Facing::N, Facing::S);
        assert_eq!(
            Action::Step { from: a1, dir: Dir::new(1), facing: n }.to(b),
            None,
            "off the board"
        );
        assert_eq!(Action::Stride { from: a1, bearing: Bearing::new(2), facing: s }.to(b), None);
        assert_eq!(
            rules
                .show(&Action::Stride { from: a1, bearing: Bearing::new(2), facing: s })
                .to_string(),
            "a1-?:S"
        );
    }
}

#[cfg(test)]
mod laws {
    use proptest::prelude::*;

    use super::*;
    use crate::testing::arb_state;

    /// Every absolute index on the default board: 61 tiles × 42.
    const INDICES: u16 = 61 * PER_TILE;

    proptest! {
        #[test]
        fn every_legal_action_is_exactly_one_candidate(s in arb_state()) {
            // The side to act's legal candidates, piece by piece in tile order, are its legal actions in
            // index order: so each legal action is one candidate, and no two candidates are one action.
            let rules = Ruleset::default();
            let occupied = occupied(&s);
            let mut found = Vec::new();
            if s.phase() == Phase::Move {
                for &piece in s.pieces(s.to_act()) {
                    let (table, strides) = rules.candidates(piece);
                    for j in 0..table.len() + strides.len() {
                        found.extend(rules.candidate(&occupied, piece, u32::try_from(j).unwrap()));
                    }
                }
            }
            prop_assert_eq!(found, rules.legal_actions(&s).collect::<Vec<_>>());
        }

        #[test]
        fn apply_accepts_exactly_the_legal_actions(s in arb_state()) {
            let rules = Ruleset::default();
            let legal: Vec<u16> = rules.legal_actions(&s).map(Action::index).collect();
            prop_assert!(legal.windows(2).all(|w| w[0] < w[1]), "indices strictly increase");
            prop_assert_eq!(legal.is_empty(), s.phase() != Phase::Move, "a side with a piece can always act");
            for i in 0..INDICES {
                let a = Action::from_index(rules.board(), i).unwrap();
                prop_assert_eq!(rules.apply_action(&s, a).is_ok(), legal.binary_search(&i).is_ok(), "{}", rules.show(&a));
            }
        }

        #[test]
        fn apply_commutes_with_every_symmetry(s in arb_state()) {
            let rules = Ruleset::default();
            let board = rules.board();
            for g in Sym::ALL {
                let image = s.map(g, board);
                for i in 0..INDICES {
                    let a = Action::from_index(board, i).unwrap();
                    prop_assert_eq!(
                        rules.apply_action(&image, a.map(g, board)),
                        rules.apply_action(&s, a).map(|next| next.map(g, board)),
                        "{:?} {}", g, rules.show(&a)
                    );
                }
            }
        }

        #[test]
        fn anything_that_parses_prints_back_byte_for_byte(text in "[a-j][0-9]{1,2}(-[a-j][0-9]{1,2})?:(N|NE|SE|S|SW|NW|X)") {
            let rules = Ruleset::default();
            if let Ok(a) = rules.parse::<Action>(&text) {
                prop_assert_eq!(rules.show(&a).to_string(), text);
            }
        }

        #[test]
        fn arbitrary_text_never_panics(text in "\\PC{0,24}") {
            let _ = Ruleset::default().parse::<Action>(&text);
        }

        #[test]
        fn mutated_actions_never_panic(i in 0..INDICES, at in any::<usize>(), byte in any::<u8>(), cut in any::<bool>()) {
            let rules = Ruleset::default();
            let mut bytes = rules.show(&Action::from_index(rules.board(), i).unwrap()).to_string().into_bytes();
            let at = at % bytes.len();
            if cut { bytes.remove(at); } else { bytes[at] = byte; }
            if let Ok(text) = String::from_utf8(bytes)
                && let Ok(a) = rules.parse::<Action>(&text)
            {
                prop_assert_eq!(rules.show(&a).to_string(), text);
            }
        }
    }
}
