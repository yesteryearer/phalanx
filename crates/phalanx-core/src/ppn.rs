//! Phalanx Position Notation (spec 5.5): `<side> <phase> <turn> <points> <piece>...[ = <result> <reason>]`.
//!
//! Parsing is strict: only the canonical form is accepted, and everything is checked against the rules
//! (whose turn it is, point totals, piece counts and order, and whether a claimed result is real).

use core::fmt;

use crate::cursor::Cursor;
use crate::hex::Facing;
use crate::list::List;
use crate::notation::{Notation, ParseError, ParseErrorKind};
use crate::ruleset::Ruleset;
use crate::state::{Kind, MAX_PIECES, Outcome, Phase, Piece, Reason, Side, State};

impl Notation for State {
    fn write(&self, rules: &Ruleset, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let board = rules.board();
        let phase = match self.phase {
            Phase::Move => 'M',
            Phase::Combat => 'C',
            Phase::Over(_) => 'E',
        };
        write!(
            out,
            "{} {phase} {} {}-{}",
            self.to_act().letter(),
            self.turn,
            self.points[0],
            self.points[1]
        )?;
        for side in Side::BOTH {
            for p in self.pieces(side) {
                let (name, facing) = (board.name(p.tile), p.facing.code());
                write!(out, " {}{}{name}{facing}{}", side.letter(), p.kind.letter(), p.health)?;
            }
        }
        if let Phase::Over(outcome) = self.phase {
            let result = outcome.winner.map_or('D', Side::letter);
            write!(out, " = {result} {}", outcome.reason.code())?;
        }
        Ok(())
    }

    fn parse(rules: &Ruleset, text: &str) -> Result<State, ParseError> {
        let mut c = Cursor::new(text);
        let head = header(rules, &mut c)?;
        let mut armies = [List::new(), List::new()];
        let mut suffix_at = None;
        while !c.is_done() {
            c.expect(b' ', "space")?;
            if head.phase == b'E' && c.peek() == Some(b'=') {
                suffix_at = Some(c.at());
                break;
            }
            let token_at = c.at();
            let (side, piece) = piece(rules, &mut c)?;
            place(rules, &mut armies, side, piece, token_at)?;
        }
        complete(rules, &mut c, &head, armies, suffix_at)
    }
}

/// The fields before the pieces, and where the points and pieces start.
struct Header {
    phase: u8,
    turn: u16,
    points: [u8; 2],
    points_at: usize,
    pieces_at: usize,
}

/// `<side> <phase> <turn> <points>`, checking the side against the turn's parity.
fn header(rules: &Ruleset, c: &mut Cursor<'_>) -> Result<Header, ParseError> {
    use ParseErrorKind::{Expected, Inconsistent, OutOfRange};
    let p = rules.params();
    let side = side_letter(c).ok_or(c.error(Expected("side")))?;
    c.expect(b' ', "space")?;
    let phase =
        c.peek().filter(|b| matches!(b, b'M' | b'C' | b'E')).ok_or(c.error(Expected("phase")))?;
    c.advance(1);
    c.expect(b' ', "space")?;
    let turn_at = c.at();
    let turn = c.number("turn")?;
    let turn = u16::try_from(turn)
        .ok()
        .filter(|t| (1..=2 * u16::from(p.round_limit)).contains(t))
        .ok_or(Cursor::error_at(turn_at, OutOfRange))?;
    if side != Side::to_act_on(turn) {
        return Err(Cursor::error_at(0, Inconsistent));
    }
    c.expect(b' ', "space")?;
    let points_at = c.at();
    let mut points = [0u8; 2];
    for (i, point) in points.iter_mut().enumerate() {
        if i == 1 {
            c.expect(b'-', "-")?;
        }
        let at = c.at();
        let n = c.number("points")?;
        *point = u8::try_from(n)
            .ok()
            .filter(|n| *n <= p.points_to_win)
            .ok_or(Cursor::error_at(at, OutOfRange))?;
    }
    Ok(Header { phase, turn, points, points_at, pieces_at: c.at() })
}

/// One piece token: `<side><kind><tile><facing><health>`.
fn piece(rules: &Ruleset, c: &mut Cursor<'_>) -> Result<(Side, Piece), ParseError> {
    use ParseErrorKind::{Expected, OutOfRange, UnknownTile};
    let side = side_letter(c).ok_or(c.error(Expected("piece")))?;
    if !c.eat(b'H') {
        return Err(c.error(Expected("kind")));
    }
    let (tile, used) = rules.board().parse_tile_prefix(c.rest()).ok_or(c.error(UnknownTile))?;
    c.advance(used);
    let letters = c.rest().iter().take_while(|b| b.is_ascii_uppercase()).count();
    let code = core::str::from_utf8(&c.rest()[..letters]).unwrap_or("");
    let facing = Facing::from_code(code).ok_or(c.error(Expected("facing")))?;
    c.advance(letters);
    let health_at = c.at();
    let health = c.number("health")?;
    let health = u8::try_from(health)
        .ok()
        .filter(|h| (1..=rules.params().hoplite.max_health).contains(h))
        .ok_or(Cursor::error_at(health_at, OutOfRange))?;
    Ok((side, Piece { tile, facing, health, kind: Kind::Hoplite }))
}

/// Adds a parsed piece, enforcing canonical order (Athens first, tiles ascending), distinct tiles and
/// the piece limit.
fn place(
    rules: &Ruleset,
    armies: &mut [List<Piece, MAX_PIECES>; 2],
    side: Side,
    piece: Piece,
    token_at: usize,
) -> Result<(), ParseError> {
    use ParseErrorKind::{Duplicate, NotCanonical, TooMany};
    let fail = |kind| Err(Cursor::error_at(token_at, kind));
    if side == Side::Athens && !armies[Side::Sparta.index()].is_empty() {
        return fail(NotCanonical);
    }
    if armies[side.other().index()].as_slice().binary_search_by_key(&piece.tile, |q| q.tile).is_ok()
    {
        return fail(Duplicate);
    }
    let army = &mut armies[side.index()];
    match army.as_slice().last() {
        Some(last) if last.tile == piece.tile => return fail(Duplicate),
        Some(last) if last.tile > piece.tile => return fail(NotCanonical),
        _ => {}
    }
    if army.len() >= usize::from(rules.params().pieces_per_side) || !army.push(piece) {
        return fail(TooMany);
    }
    Ok(())
}

/// The phase, and a finished game's claimed outcome, then the whole-position checks.
fn complete(
    rules: &Ruleset,
    c: &mut Cursor<'_>,
    head: &Header,
    armies: [List<Piece, MAX_PIECES>; 2],
    suffix_at: Option<usize>,
) -> Result<State, ParseError> {
    use ParseErrorKind::{Expected, Inconsistent};
    let (points, turn) = (head.points, head.turn);
    let phase = match (head.phase, suffix_at) {
        (b'E', Some(at)) => {
            c.expect(b'=', "=")?;
            c.expect(b' ', "space")?;
            let winner = match c.peek() {
                Some(b'A') => Some(Side::Athens),
                Some(b'S') => Some(Side::Sparta),
                Some(b'D') => None,
                _ => return Err(c.error(Expected("result"))),
            };
            c.advance(1);
            c.expect(b' ', "space")?;
            let code = core::str::from_utf8(c.rest()).unwrap_or("");
            let reason = Reason::from_code(code).ok_or(c.error(Expected("reason")))?;
            let outcome = Outcome { winner, reason };
            let state = State { armies, points, turn, phase: Phase::Over(outcome) };
            return if outcome_holds(rules, &state, outcome) {
                Ok(state)
            } else {
                Err(Cursor::error_at(at, Inconsistent))
            };
        }
        (b'E', None) => return Err(c.error(Expected("="))),
        (b'M', _) => Phase::Move,
        _ => Phase::Combat,
    };
    if points.iter().any(|&n| n >= rules.params().points_to_win) {
        return Err(Cursor::error_at(head.points_at, Inconsistent));
    }
    if armies.iter().any(List::is_empty) {
        return Err(Cursor::error_at(head.pieces_at, Inconsistent));
    }
    Ok(State { armies, points, turn, phase })
}

fn side_letter(c: &mut Cursor<'_>) -> Option<Side> {
    let side = match c.peek()? {
        b'A' => Side::Athens,
        b'S' => Side::Sparta,
        _ => return None,
    };
    c.advance(1);
    Some(side)
}

/// Whether a finished position's claimed outcome is what the rules would have produced.
fn outcome_holds(rules: &Ruleset, s: &State, outcome: Outcome) -> bool {
    let target = rules.params().points_to_win;
    let [athens, sparta] = Side::BOTH.map(|side| s.pieces(side).len());
    let below_target = Side::BOTH.iter().all(|&side| s.points(side) < target);
    match (outcome.reason, outcome.winner) {
        (Reason::Centre, Some(w)) => {
            s.points(w) == target
                && s.points(w.other()) < target
                && s.to_act() == w
                && crate::turn::holds_centre(rules, s, w)
        }
        (Reason::Centre | Reason::Resignation, None) => false,
        (Reason::Annihilation, Some(w)) => {
            below_target && !s.pieces(w).is_empty() && s.pieces(w.other()).is_empty()
        }
        (Reason::Annihilation, None) => below_target && athens == 0 && sparta == 0,
        (Reason::RoundLimit, winner) => {
            below_target
                && s.turn() == 2 * u16::from(rules.params().round_limit)
                && athens > 0
                && sparta > 0
                && winner == crate::turn::adjudicate(s)
        }
        (Reason::Time | Reason::Resignation, _) => below_target,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::ParseErrorKind::{
        Duplicate, Expected, Inconsistent, NotCanonical, OutOfRange, TooMany, UnknownTile,
    };

    const START: &str = "A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4";

    fn round_trip(text: &str) {
        let rules = Ruleset::default();
        let state: State = rules.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!(rules.show(&state).to_string(), text);
    }

    fn fails(text: &str, at: usize, kind: ParseErrorKind) {
        let rules = Ruleset::default();
        assert_eq!(rules.parse::<State>(text), Err(ParseError { at, kind }), "{text}");
    }

    #[test]
    fn canonical_positions_round_trip() {
        round_trip(START);
        round_trip(
            "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3",
        );
        round_trip(
            "A C 1 0-0 AHa2N4 AHb2N4 AHd2N4 AHe2N4 AHf2N4 AHc3N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4",
        );
        round_trip("A E 11 5-0 AHe5N4 SHi9S4 = A centre");
        round_trip("A E 7 0-0 = D annihilation");
        round_trip("S E 66 1-0 SHe5S3 = S annihilation");
        round_trip("S E 120 4-4 AHe5N4 SHh8S4 SHi9S4 = S round-limit");
    }

    #[test]
    fn the_parsed_start_is_the_initial_state() {
        let rules = Ruleset::default();
        assert_eq!(rules.parse::<State>(START), Ok(rules.initial()));
    }

    #[test]
    fn errors_name_their_kind_and_offset() {
        fails("X M 1 0-0 AHa2N4 SHi8S4", 0, Expected("side"));
        fails("A Q 1 0-0 AHa2N4 SHi8S4", 2, Expected("phase"));
        fails("A M 0 0-0 AHa2N4 SHi8S4", 4, OutOfRange);
        fails("A M 121 0-0 AHa2N4 SHi8S4", 4, OutOfRange);
        fails("S M 1 0-0 AHa2N4 SHi8S4", 0, Inconsistent);
        fails("A M 1 0-0 AHa2N4 AHa2N4 SHi8S4", 17, Duplicate);
        fails("A M 1 0-0 AHa2N4 SHa2S4", 17, Duplicate);
        fails("A M 1 0-0 AHb2N4 AHa2N4 SHi8S4", 17, NotCanonical);
        fails("A M 1 0-0 SHi8S4 AHa2N4", 17, NotCanonical);
        fails("A M 1 0-0 AHa2N0 SHi8S4", 15, OutOfRange);
        fails("A M 1 0-0 AHa2N5 SHi8S4", 15, OutOfRange);
        fails("A M 1 0-0 AXa2N4 SHi8S4", 11, Expected("kind"));
        fails("A M 1 0-0 AHj2N4 SHi8S4", 12, UnknownTile);
        fails("A M 1 0-0 AHa2X4 SHi8S4", 14, Expected("facing"));
        fails("A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 AHa3N4 SHi8S4", 52, TooMany);
        fails("A M 5 5-0 AHe5N4 SHi9S4", 6, Inconsistent);
        fails("A E 11 4-0 AHe5N4 SHi9S4 = A centre", 25, Inconsistent);
        fails("A M 3 0-0 AHa2N4", 9, Inconsistent);
    }

    #[test]
    fn spacing_and_spelling_must_be_canonical() {
        fails("A M 1  0-0 AHa2N4 SHi8S4", 6, Expected("points"));
        fails("A M 1 0-0 AHa2N4 SHi8S4 ", 24, Expected("piece"));
        fails("A M 1 0-0 AHa2N04 SHi8S4", 15, NotCanonical);
        fails("A M 01 0-0 AHa2N4 SHi8S4", 4, NotCanonical);
        fails("A M 1 0-0 AHa2N4 SHi8S4 = A centre", 24, Expected("piece"));
        fails("A E 7 0-0", 9, Expected("="));
        fails("A E 7 0-0 = X annihilation", 12, Expected("result"));
        fails("A E 7 0-0 = D annihilate", 14, Expected("reason"));
        fails("A E 7 0-0 = D annihilation ", 14, Expected("reason"));
        fails("", 0, Expected("side"));
    }

    #[test]
    fn claimed_results_must_be_real() {
        // A centre win needs the winner to hold the centre, have exactly the target and be to act.
        fails("A E 11 5-0 AHe5N4 SHe6S4 = A centre", 25, Inconsistent);
        fails("S E 12 5-0 AHe5N4 SHi9S4 = A centre", 25, Inconsistent);
        // Annihilation needs the loser to have no pieces.
        fails("S E 66 1-0 AHa2N4 SHe5S3 = S annihilation", 25, Inconsistent);
        // The round limit comes only after turn 120 and follows points, then pieces.
        fails("S E 118 4-4 AHe5N4 SHh8S4 SHi9S4 = S round-limit", 33, Inconsistent);
        fails("S E 120 4-4 AHe5N4 SHh8S4 SHi9S4 = A round-limit", 33, Inconsistent);
    }
}

#[cfg(test)]
mod laws {
    use proptest::prelude::*;

    use super::*;

    const CANONICAL: [&str; 5] = [
        "A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4",
        "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3",
        "A E 11 5-0 AHe5N4 SHi9S4 = A centre",
        "A E 7 0-0 = D annihilation",
        "S E 120 4-4 AHe5N4 SHh8S4 SHi9S4 = S round-limit",
    ];

    prop_compose! {
        /// A valid position in phase M or C under the default ruleset: 1 to 6 pieces a side on
        /// distinct tiles, any facings and health, any turn, points below the target.
        fn arb_state()(
            tiles in proptest::collection::btree_set(0u8..61, 2..=12),
            split_seed in any::<usize>(),
            looks in proptest::collection::vec((0u8..6, 1u8..=4), 12),
            turn in 1u16..=120,
            points in (0u8..5, 0u8..5),
            combat in any::<bool>(),
        ) -> State {
            let tiles: Vec<u8> = tiles.into_iter().collect();
            let n = tiles.len();
            let (lo, hi) = (n.saturating_sub(6).max(1), 6.min(n - 1));
            let split = lo + split_seed % (hi - lo + 1);
            let board = Ruleset::default().board().clone();
            let mut armies = [List::new(), List::new()];
            for (i, &index) in tiles.iter().enumerate() {
                let (facing, health) = looks[i];
                let piece = Piece { tile: board.tile_at(index).unwrap(), facing: Facing::new(facing), health, kind: Kind::Hoplite };
                assert!(armies[usize::from(i >= split)].push(piece));
            }
            State { armies, points: [points.0, points.1], turn, phase: if combat { Phase::Combat } else { Phase::Move } }
        }
    }

    proptest! {
        #[test]
        fn printing_then_parsing_gives_the_position_back(s in arb_state()) {
            let rules = Ruleset::default();
            let text = rules.show(&s).to_string();
            prop_assert_eq!(rules.parse::<State>(&text), Ok(s));
        }

        #[test]
        fn anything_that_parses_prints_back_byte_for_byte(text in "[ASMCEHDNW0-9a-i=\\- ]{0,40}") {
            let rules = Ruleset::default();
            if let Ok(s) = rules.parse::<State>(&text) {
                prop_assert_eq!(rules.show(&s).to_string(), text);
            }
        }

        #[test]
        fn arbitrary_text_never_panics(text in "\\PC{0,80}") {
            let _ = Ruleset::default().parse::<State>(&text);
        }

        #[test]
        fn mutated_positions_never_panic(base in 0usize..5, at in any::<usize>(), byte in any::<u8>(), cut in any::<bool>()) {
            let rules = Ruleset::default();
            let mut bytes = CANONICAL[base].as_bytes().to_vec();
            let at = at % bytes.len();
            if cut { bytes.remove(at); } else { bytes[at] = byte; }
            if let Ok(text) = String::from_utf8(bytes)
                && let Ok(s) = rules.parse::<State>(&text)
            {
                prop_assert_eq!(rules.show(&s).to_string(), text);
            }
        }
    }
}
