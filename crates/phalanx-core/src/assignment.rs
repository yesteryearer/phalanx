//! Target choices (spec 3.7, 5.4): a side's pick for each of its strikers with two options.

use core::fmt;

use crate::board::{Board, Tile};
use crate::cursor::Cursor;
use crate::list::List;
use crate::notation::{Notation, ParseError, ParseErrorKind};
use crate::ruleset::Ruleset;
use crate::state::{MAX_PIECES, Side};
use crate::symmetry::{Sym, Symmetric};

/// One choice: the striker's tile and the tile of the enemy it strikes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pick {
    /// The striker's tile.
    pub striker: Tile,
    /// The target's tile.
    pub target: Tile,
}

/// A side's picks, sorted by striker tile, at most one per striker. In notation (spec 5.4) the side
/// comes first, then each pick as `striker>target`.
///
/// ```
/// use phalanx_core::{Assignment, Ruleset, Side};
///
/// let rules = Ruleset::default();
/// let board = rules.board();
/// let (side, picks): (Side, Assignment) = rules.parse("A: g6>f6").unwrap();
/// assert_eq!(side, Side::Athens);
/// assert_eq!(picks.target_of(board.parse_tile("g6").unwrap()), board.parse_tile("f6"));
/// assert_eq!(rules.show(&(side, picks)).to_string(), "A: g6>f6");
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[must_use]
pub struct Assignment(List<Pick, MAX_PIECES>);

impl Assignment {
    /// No picks: what a side with no two-option strikers submits.
    pub fn new() -> Assignment {
        Assignment(List::new())
    }

    /// The picks, sorted by striker tile.
    pub fn picks(&self) -> &[Pick] {
        self.0.as_slice()
    }

    /// Adds a pick in striker order. Returns false, changing nothing, if the striker already has a pick
    /// or the assignment is full.
    pub fn insert(&mut self, pick: Pick) -> bool {
        let Err(at) = self.picks().binary_search_by_key(&pick.striker, |p| p.striker) else {
            return false;
        };
        if !self.0.push(pick) {
            return false;
        }
        self.0.as_mut_slice()[at..].rotate_right(1);
        true
    }

    /// The target picked for `striker`, if any.
    pub fn target_of(&self, striker: Tile) -> Option<Tile> {
        let picks = self.picks();
        picks.binary_search_by_key(&striker, |p| p.striker).ok().map(|i| picks[i].target)
    }
}

impl Symmetric for Pick {
    fn map(&self, g: Sym, board: &Board) -> Pick {
        Pick { striker: self.striker.map(g, board), target: self.target.map(g, board) }
    }
}

impl Symmetric for Assignment {
    fn map(&self, g: Sym, board: &Board) -> Assignment {
        let mut out = self.0;
        for p in out.as_mut_slice() {
            *p = p.map(g, board);
        }
        out.as_mut_slice().sort_unstable_by_key(|p: &Pick| p.striker);
        Assignment(out)
    }
}

/// `A: g6>f6 h7>h8`: the side, then each pick in striker order. An empty assignment has no notation of
/// its own (spec 5.4): containers such as records leave it out.
impl Notation for (Side, Assignment) {
    fn write(&self, rules: &Ruleset, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let board = rules.board();
        write!(out, "{}:", self.0.letter())?;
        for p in self.1.picks() {
            write!(out, " {}>{}", board.name(p.striker), board.name(p.target))?;
        }
        Ok(())
    }

    fn parse(rules: &Ruleset, text: &str) -> Result<(Side, Assignment), ParseError> {
        use ParseErrorKind::{Duplicate, Expected, NotCanonical, TooMany, UnknownTile};
        let board = rules.board();
        let mut c = Cursor::new(text);
        let side = match c.peek() {
            Some(b'A') => Side::Athens,
            Some(b'S') => Side::Sparta,
            _ => return Err(c.error(Expected("side"))),
        };
        c.advance(1);
        c.expect(b':', ":")?;
        let mut assignment = Assignment::new();
        loop {
            if c.is_done() {
                return if assignment.picks().is_empty() {
                    Err(c.error(Expected("striker")))
                } else {
                    Ok((side, assignment))
                };
            }
            c.expect(b' ', "space")?;
            if c.is_done() {
                return Err(c.error(Expected("striker")));
            }
            let pick_at = c.at();
            let (striker, used) = board.parse_tile_prefix(c.rest()).ok_or(c.error(UnknownTile))?;
            c.advance(used);
            c.expect(b'>', ">")?;
            let (target, used) = board.parse_tile_prefix(c.rest()).ok_or(c.error(UnknownTile))?;
            c.advance(used);
            match assignment.picks().last() {
                Some(last) if last.striker == striker => {
                    return Err(Cursor::error_at(pick_at, Duplicate));
                }
                Some(last) if last.striker > striker => {
                    return Err(Cursor::error_at(pick_at, NotCanonical));
                }
                _ => {}
            }
            if !assignment.insert(Pick { striker, target }) {
                return Err(Cursor::error_at(pick_at, TooMany));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::ParseErrorKind::{
        Duplicate, Expected, NotCanonical, TooMany, UnknownTile,
    };

    fn parse(text: &str) -> Result<(Side, Assignment), ParseError> {
        Ruleset::default().parse(text)
    }

    #[test]
    fn canonical_assignments_round_trip() {
        let rules = Ruleset::default();
        for text in ["A: g6>f6", "S: e5>e4 c6>c5", "S: e5>d4"] {
            let parsed = parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
            assert_eq!(rules.show(&parsed).to_string(), text);
        }
        let (side, a) = parse("S: e5>e4 c6>c5").unwrap();
        let b = rules.board();
        assert_eq!(side, Side::Sparta);
        assert_eq!(a.target_of(b.parse_tile("e5").unwrap()), b.parse_tile("e4"));
        assert_eq!(a.target_of(b.parse_tile("c6").unwrap()), b.parse_tile("c5"));
        assert_eq!(a.target_of(b.parse_tile("d6").unwrap()), None);
    }

    #[test]
    fn non_canonical_assignments_are_refused() {
        let fails = |text: &str, at: usize, kind| {
            assert_eq!(parse(text), Err(ParseError { at, kind }), "{text}");
        };
        fails("S: c6>c5 e5>e4", 9, NotCanonical);
        fails("A: g6>f6 g6>g7", 9, Duplicate);
        fails("A:", 2, Expected("striker"));
        fails("A: ", 3, Expected("striker"));
        fails("A: g6f6", 5, Expected(">"));
        fails("A: g6>f6 ", 9, Expected("striker"));
        fails("A: g6>f6x", 8, Expected("space"));
        fails("A:  g6>f6", 3, UnknownTile);
        fails("A: j6>f6", 3, UnknownTile);
        fails("A: g6>", 6, UnknownTile);
        fails("X: g6>f6", 0, Expected("side"));
        fails("", 0, Expected("side"));
        fails("A g6>f6", 1, Expected(":"));
    }

    #[test]
    fn an_assignment_holds_at_most_sixteen_picks() {
        // A side has at most sixteen pieces, so a seventeenth pick is refused.
        let rules = Ruleset::default();
        let b = rules.board();
        let names: Vec<String> =
            (0..17).map(|i| b.name(b.tile_at(i).unwrap()).to_string()).collect();
        let text = |n: usize| {
            let picks: Vec<String> = names[..n].iter().map(|s| format!("{s}>e5")).collect();
            format!("A: {}", picks.join(" "))
        };
        assert_eq!(parse(&text(16)).map(|(_, a)| a.picks().len()), Ok(16));
        let at = text(16).len() + 1;
        assert_eq!(parse(&text(17)), Err(ParseError { at, kind: TooMany }));
    }

    #[test]
    fn inserting_keeps_striker_order_and_refuses_duplicates() {
        let rules = Ruleset::default();
        let b = rules.board();
        let t = |n: &str| b.parse_tile(n).unwrap();
        let mut a = Assignment::new();
        assert!(a.insert(Pick { striker: t("e5"), target: t("e4") }));
        assert!(a.insert(Pick { striker: t("c6"), target: t("c5") }));
        assert!(!a.insert(Pick { striker: t("e5"), target: t("d4") }), "one pick per striker");
        let strikers: Vec<Tile> = a.picks().iter().map(|p| p.striker).collect();
        assert_eq!(strikers, [t("e5"), t("c6")], "e5 (rank 5) comes before c6 (rank 6)");
        assert_eq!(a.target_of(t("e5")), Some(t("e4")), "the refused pick changed nothing");
    }

    #[test]
    fn symmetries_keep_the_picks_in_striker_order() {
        let rules = Ruleset::default();
        let b = rules.board();
        let (side, a) = parse("S: e5>e4 c6>c5").unwrap();
        // The half turn sends c6 to g4, which comes before e5; the mirror sends it to h6, after e5.
        assert_eq!(rules.show(&(side, a.map(Sym::ROT180, b))).to_string(), "S: g4>g5 e5>e6");
        assert_eq!(rules.show(&(side, a.map(Sym::MIRROR, b))).to_string(), "S: e5>d4 h6>g5");
    }
}

#[cfg(test)]
mod laws {
    use proptest::prelude::*;

    use super::*;

    prop_compose! {
        /// A side and 1 to 16 picks for distinct strikers, with targets anywhere on the default board.
        fn arb_assignment()(
            athens in any::<bool>(),
            strikers in proptest::collection::btree_set(0u8..61, 1..=16),
            targets in proptest::collection::vec(0u8..61, 16),
        ) -> (Side, Assignment) {
            let rules = Ruleset::default();
            let tile = |i| rules.board().tile_at(i).unwrap();
            let mut a = Assignment::new();
            for (&striker, &target) in strikers.iter().zip(&targets) {
                assert!(a.insert(Pick { striker: tile(striker), target: tile(target) }));
            }
            (if athens { Side::Athens } else { Side::Sparta }, a)
        }
    }

    proptest! {
        #[test]
        fn printing_then_parsing_gives_the_assignment_back(sa in arb_assignment()) {
            let rules = Ruleset::default();
            let text = rules.show(&sa).to_string();
            prop_assert_eq!(rules.parse::<(Side, Assignment)>(&text), Ok(sa));
        }

        #[test]
        fn anything_that_parses_prints_back_byte_for_byte(text in "[AS]:( [a-i][1-9]>[a-i][1-9]){0,4}") {
            let rules = Ruleset::default();
            if let Ok(sa) = rules.parse::<(Side, Assignment)>(&text) {
                prop_assert_eq!(rules.show(&sa).to_string(), text);
            }
        }

        #[test]
        fn arbitrary_text_never_panics(text in "\\PC{0,60}") {
            let _ = Ruleset::default().parse::<(Side, Assignment)>(&text);
        }

        #[test]
        fn mutated_assignments_never_panic(sa in arb_assignment(), at in any::<usize>(), byte in any::<u8>(), cut in any::<bool>()) {
            let rules = Ruleset::default();
            let mut bytes = rules.show(&sa).to_string().into_bytes();
            let at = at % bytes.len();
            if cut { bytes.remove(at); } else { bytes[at] = byte; }
            if let Ok(text) = String::from_utf8(bytes)
                && let Ok(parsed) = rules.parse::<(Side, Assignment)>(&text)
            {
                prop_assert_eq!(rules.show(&parsed).to_string(), text);
            }
        }

        #[test]
        fn symmetries_act_as_a_group(sa in arb_assignment()) {
            let board = Ruleset::default().board().clone();
            let a = sa.1;
            prop_assert_eq!(a.map(Sym::IDENTITY, &board), a);
            for g in Sym::ALL {
                let image = a.map(g, &board);
                prop_assert!(image.picks().windows(2).all(|w| w[0].striker < w[1].striker), "striker order");
                for h in Sym::ALL {
                    prop_assert_eq!(image.map(h, &board), a.map(g.then(h), &board));
                }
            }
        }
    }
}
