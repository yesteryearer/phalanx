//! Sides, pieces, phases and the game state (spec 3.3–3.5), and the starting position.

use crate::board::{Board, Tile};
use crate::hex::Facing;
use crate::list::List;
use crate::ruleset::Ruleset;
use crate::symmetry::{Sym, Symmetric};

/// The most pieces a side can have (spec 4).
pub(crate) const MAX_PIECES: usize = 16;

/// One of the two sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[must_use]
pub enum Side {
    /// Moves first, from the bottom of the board.
    #[default]
    Athens,
    /// Moves second, from the top.
    Sparta,
}

impl Side {
    /// Both sides, Athens first.
    pub const BOTH: [Side; 2] = [Side::Athens, Side::Sparta];

    /// The opponent.
    pub const fn other(self) -> Side {
        match self {
            Side::Athens => Side::Sparta,
            Side::Sparta => Side::Athens,
        }
    }

    /// The notation letter: `A` or `S`.
    pub const fn letter(self) -> char {
        match self {
            Side::Athens => 'A',
            Side::Sparta => 'S',
        }
    }

    /// The side whose turn `turn` is: Athens on odd turns, Sparta on even ones.
    pub const fn to_act_on(turn: u16) -> Side {
        if turn % 2 == 1 { Side::Athens } else { Side::Sparta }
    }

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// A kind of piece. v1 has only the hoplite; adding a kind adds a movement rule and a stats row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The Greek hoplite.
    #[default]
    Hoplite,
}

impl Kind {
    /// The notation letter.
    pub const fn letter(self) -> char {
        match self {
            Kind::Hoplite => 'H',
        }
    }
}

/// A piece on the board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Piece {
    /// Where it stands.
    pub tile: Tile,
    /// The corner it faces.
    pub facing: Facing,
    /// Health left; a piece at 0 is removed.
    pub health: u8,
    /// What kind of piece it is.
    pub kind: Kind,
    /// Whether it has made a step or a two-tile step (spec 3.6). Until it has, it may take a two-tile
    /// step; turning in place does not count.
    pub stepped: bool,
}

/// Why a game ended (spec 3.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// Five centre points.
    Centre,
    /// Every enemy piece destroyed.
    Annihilation,
    /// Adjudicated after the last turn.
    RoundLimit,
    /// A clock ran out. Only the session produces this.
    Time,
    /// A side resigned. Only the session produces this.
    Resignation,
}

impl Reason {
    /// The notation code.
    pub const fn code(self) -> &'static str {
        match self {
            Reason::Centre => "centre",
            Reason::Annihilation => "annihilation",
            Reason::RoundLimit => "round-limit",
            Reason::Time => "time",
            Reason::Resignation => "resignation",
        }
    }

    /// The reason for a notation code.
    pub fn from_code(code: &str) -> Option<Reason> {
        [
            Reason::Centre,
            Reason::Annihilation,
            Reason::RoundLimit,
            Reason::Time,
            Reason::Resignation,
        ]
        .into_iter()
        .find(|r| r.code() == code)
    }
}

/// How a game ended: the winner, or `None` for a draw, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Outcome {
    /// The winner; `None` is a draw.
    pub winner: Option<Side>,
    /// Why the game ended.
    pub reason: Reason,
}

/// Where a turn stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// The side to act owes an action.
    Move,
    /// The action has been played; the combat is pending.
    Combat,
    /// The game is over.
    Over(Outcome),
}

/// A position. Each army is kept sorted by tile, so equal positions compare equal and print the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct State {
    pub(crate) armies: [List<Piece, MAX_PIECES>; 2],
    pub(crate) points: [u8; 2],
    pub(crate) turn: u16,
    pub(crate) phase: Phase,
}

impl State {
    /// The turn number, from 1.
    pub const fn turn(&self) -> u16 {
        self.turn
    }

    /// The phase.
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// The side whose turn it is: Athens on odd turns, Sparta on even ones. In the combat phase this is
    /// the side that just moved.
    pub const fn to_act(&self) -> Side {
        Side::to_act_on(self.turn)
    }

    /// A side's points.
    pub const fn points(&self, side: Side) -> u8 {
        self.points[side.index()]
    }

    /// A side's pieces, in tile order.
    pub fn pieces(&self, side: Side) -> &[Piece] {
        self.armies[side.index()].as_slice()
    }

    /// How the game ended, once it has.
    pub const fn outcome(&self) -> Option<Outcome> {
        match self.phase {
            Phase::Over(outcome) => Some(outcome),
            Phase::Move | Phase::Combat => None,
        }
    }

    /// The piece on `tile`, and its side.
    pub fn piece_at(&self, tile: Tile) -> Option<(Side, Piece)> {
        Side::BOTH.into_iter().find_map(|side| {
            let army = self.pieces(side);
            army.binary_search_by_key(&tile, |p| p.tile).ok().map(|i| (side, army[i]))
        })
    }
}

/// Who stands on each tile, built once by a combat or formation query so that each lookup is a single
/// array access rather than a search of both armies.
#[derive(Clone, Copy)]
pub(crate) struct Occupancy<'a> {
    state: &'a State,
    /// For each tile index: 0 when it is empty, otherwise 1 + the piece's place in Athens' army, or
    /// 1 + `MAX_PIECES` + its place in Sparta's.
    at: [u8; 256],
}

impl<'a> Occupancy<'a> {
    /// The occupancy of `state`'s board.
    pub(crate) fn new(state: &'a State) -> Occupancy<'a> {
        let mut at = [0u8; 256];
        for (side, first) in [(Side::Athens, 1), (Side::Sparta, 1 + MAX_PIECES)] {
            for (i, p) in state.pieces(side).iter().enumerate() {
                if let Ok(code) = u8::try_from(first + i) {
                    at[usize::from(p.tile.index())] = code;
                }
            }
        }
        Occupancy { state, at }
    }

    /// The position.
    pub(crate) const fn state(&self) -> &'a State {
        self.state
    }

    /// The piece on `tile`, and its side.
    pub(crate) fn piece_at(&self, tile: Tile) -> Option<(Side, Piece)> {
        let (side, i) = match usize::from(self.at[usize::from(tile.index())]) {
            0 => return None,
            code if code <= MAX_PIECES => (Side::Athens, code - 1),
            code => (Side::Sparta, code - 1 - MAX_PIECES),
        };
        self.state.pieces(side).get(i).map(|&p| (side, p))
    }

    /// The side of the piece on `tile`.
    pub(crate) fn owner(&self, tile: Tile) -> Option<Side> {
        match usize::from(self.at[usize::from(tile.index())]) {
            0 => None,
            code if code <= MAX_PIECES => Some(Side::Athens),
            _ => Some(Side::Sparta),
        }
    }
}

impl Ruleset {
    /// The starting position (spec 3.4): each side's pieces fill the row at `start_row` from the centre,
    /// then each row behind it, and the last row's remainder is centred in it. Athens stands below facing
    /// N, and Sparta is its half-turn image facing S, all at full health and none yet stepped.
    ///
    /// ```
    /// let rules = phalanx_core::Ruleset::default();
    /// let start = rules.initial();
    /// assert_eq!(
    ///     rules.show(&start).to_string(),
    ///     "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* \
    ///      SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*"
    /// );
    /// assert_eq!(rules.legal_actions(&start).count(), 221);
    /// ```
    pub fn initial(&self) -> State {
        let p = self.params();
        let board = self.board();
        let [r, first, n] =
            [p.radius, p.start_row, p.pieces_per_side].map(|x| i8::try_from(x).unwrap_or(0));
        let mut armies = [List::new(), List::new()];
        let mut left = n;
        for row in first..=r {
            let len = 2 * r - row + 1;
            let here = left.min(len);
            let start = (len - here) / 2 - r;
            for q in start..start + here {
                for (side, (tq, tr), facing) in
                    [(Side::Athens, (q, row), Facing::N), (Side::Sparta, (-q, -row), Facing::S)]
                {
                    if let Some(tile) = board.tile(tq, tr) {
                        let piece = Piece {
                            tile,
                            facing,
                            health: p.hoplite.max_health,
                            kind: Kind::Hoplite,
                            stepped: false,
                        };
                        let _ = armies[side.index()].push(piece);
                    }
                }
            }
            left -= here;
        }
        for army in &mut armies {
            army.as_mut_slice().sort_unstable_by_key(|piece| piece.tile);
        }
        State { armies, points: [0, 0], turn: 1, phase: Phase::Move }
    }
}

impl Symmetric for State {
    fn map(&self, g: Sym, board: &Board) -> State {
        let mut s = *self;
        for army in &mut s.armies {
            for piece in army.as_mut_slice() {
                piece.tile = piece.tile.map(g, board);
                piece.facing = g.facing(piece.facing);
            }
            army.as_mut_slice().sort_unstable_by_key(|piece| piece.tile);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruleset::Params;

    fn start(params: Params) -> String {
        let rules = Ruleset::new(params).unwrap();
        rules.show(&rules.initial()).to_string()
    }

    #[test]
    fn the_standard_start() {
        // Eleven a side, filling the two rows nearest each side's edge (spec 3.4).
        assert_eq!(
            start(Params::default()),
            "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* \
             SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*"
        );
    }

    #[test]
    fn a_larger_board() {
        assert_eq!(
            start(Params { radius: 5, pieces_per_side: 7, start_row: 4, ..Params::default() }),
            "A M 1 0-0 AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* AHg2N4* \
             SHe10S4* SHf10S4* SHg10S4* SHh10S4* SHi10S4* SHj10S4* SHk10S4*"
        );
    }

    #[test]
    fn fewer_pieces_are_centred() {
        assert_eq!(
            start(Params { pieces_per_side: 4, ..Params::default() }),
            "A M 1 0-0 AHb2N4* AHc2N4* AHd2N4* AHe2N4* SHe8S4* SHf8S4* SHg8S4* SHh8S4*"
        );
        assert_eq!(
            start(Params { pieces_per_side: 5, ..Params::default() }),
            "A M 1 0-0 AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4*"
        );
    }

    #[test]
    fn rows_fill_outward() {
        // Eleven fill the rows at distances 3 and 4: the v2 start.
        assert_eq!(
            start(Params { pieces_per_side: 11, ..Params::default() }),
            "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* \
             SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*"
        );
        // Eight fill the row at distance 3 and centre two in the next, whose odd gap leaves its extra
        // tile at Athens' higher-file end.
        assert_eq!(
            start(Params { pieces_per_side: 8, ..Params::default() }),
            "A M 1 0-0 AHb1N4* AHc1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* \
             SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHg9S4* SHh9S4*"
        );
        // Twelve on the radius-5 board: seven fill the row at distance 4, and five of six the last.
        assert_eq!(
            start(Params { radius: 5, pieces_per_side: 12, start_row: 4, ..Params::default() }),
            "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* \
             AHg2N4* SHe10S4* SHf10S4* SHg10S4* SHh10S4* SHi10S4* SHj10S4* SHk10S4* SHg11S4* SHh11S4* SHi11S4* \
             SHj11S4* SHk11S4*"
        );
    }

    /// The half turn maps every start's Athens onto its Sparta. The mirror maps a start onto itself
    /// unless a row's gap is odd: 5 pieces leave one tile of the row at distance 3, and 8 leave three
    /// of the row behind it.
    #[test]
    fn the_start_is_symmetric() {
        for (pieces, mirrored) in
            [(4, true), (5, false), (6, true), (8, false), (9, true), (11, true)]
        {
            let rules =
                Ruleset::new(Params { pieces_per_side: pieces, ..Params::default() }).unwrap();
            let (s, b) = (rules.initial(), rules.board());
            assert_eq!(s.map(Sym::MIRROR, b) == s, mirrored, "{pieces} pieces: the mirror");
            let mut athens: Vec<(Tile, Facing)> = s
                .pieces(Side::Athens)
                .iter()
                .map(|p| (p.tile.map(Sym::ROT180, b), Sym::ROT180.facing(p.facing)))
                .collect();
            athens.sort_unstable();
            let sparta: Vec<(Tile, Facing)> =
                s.pieces(Side::Sparta).iter().map(|p| (p.tile, p.facing)).collect();
            assert_eq!(athens, sparta, "{pieces} pieces: the half turn maps Athens onto Sparta");
        }
    }

    #[test]
    fn accessors_on_the_start() {
        let rules = Ruleset::default();
        let (s, b) = (rules.initial(), rules.board());
        assert_eq!(
            (s.turn(), s.to_act(), s.phase(), s.outcome()),
            (1, Side::Athens, Phase::Move, None)
        );
        assert_eq!(s.points(Side::Athens) + s.points(Side::Sparta), 0);
        let at = |name: &str| s.piece_at(b.parse_tile(name).unwrap());
        assert_eq!(at("e5"), None);
        assert_eq!(
            at("a2").map(|(side, p)| (side, p.facing, p.health)),
            Some((Side::Athens, Facing::N, 4))
        );
        assert_eq!(at("i8").map(|(side, p)| (side, p.facing)), Some((Side::Sparta, Facing::S)));
    }

    #[test]
    fn a_finished_game_prints_its_result() {
        let rules = Ruleset::default();
        let over = State {
            armies: [List::new(), List::new()],
            points: [0, 0],
            turn: 7,
            phase: Phase::Over(Outcome { winner: None, reason: Reason::Annihilation }),
        };
        assert_eq!(rules.show(&over).to_string(), "A E 7 0-0 = D annihilation");
        assert_eq!(Reason::from_code("round-limit"), Some(Reason::RoundLimit));
        assert_eq!(Reason::from_code("Centre"), None);
    }
}
