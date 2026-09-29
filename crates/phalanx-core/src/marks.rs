//! Marks (spec 5.4): what a turn's combat did, written at the end of its line in a record: the hoplites
//! that fell, then the point the next turn's scoring moment gave.

use core::fmt;

use crate::board::Tile;
use crate::combat::CombatReport;
use crate::cursor::Cursor;
use crate::list::List;
use crate::notation::{Notation, ParseError, ParseErrorKind};
use crate::ruleset::Ruleset;
use crate::state::{MAX_PIECES, Side};

/// What a turn's combat did (spec 5.4): the tiles of the hoplites that fell, in tile order, and the
/// side that scored at the next turn's scoring moment, if one did. A turn in which nothing fell and
/// nobody scored has no marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Marks {
    fell: List<Tile, { 2 * MAX_PIECES }>,
    scored: Option<Side>,
}

impl Marks {
    /// The marks of a combat, from its report.
    pub fn of(report: &CombatReport) -> Marks {
        let mut fell = List::new();
        for &tile in report.removed() {
            // The report's list of removals has the same capacity.
            let _ = fell.push(tile);
        }
        Marks { fell, scored: report.scored() }
    }

    /// The tiles of the hoplites that fell, in tile order.
    pub fn fell(&self) -> &[Tile] {
        self.fell.as_slice()
    }

    /// The side that scored at the next turn's scoring moment, if one did.
    pub const fn scored(&self) -> Option<Side> {
        self.scored
    }

    /// Whether the turn left no mark: nothing fell and nobody scored.
    pub fn is_empty(&self) -> bool {
        self.fell.is_empty() && self.scored.is_none()
    }
}

/// `xe5 xe6 +A`: each hoplite that fell, by its tile in tile order, then the side that scored. No marks
/// have no text, so records leave them out.
impl Notation for Marks {
    fn write(&self, rules: &Ruleset, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let board = rules.board();
        let mut space = "";
        for &tile in self.fell() {
            write!(out, "{space}x{}", board.name(tile))?;
            space = " ";
        }
        if let Some(side) = self.scored {
            write!(out, "{space}+{}", side.letter())?;
        }
        Ok(())
    }

    fn parse(rules: &Ruleset, text: &str) -> Result<Marks, ParseError> {
        use ParseErrorKind::{Duplicate, Expected, NotCanonical, TooMany, UnknownTile};
        let board = rules.board();
        let mut c = Cursor::new(text);
        let mut marks = Marks::default();
        while !c.is_done() {
            if c.at() > 0 {
                c.expect(b' ', "space")?;
            }
            let at = c.at();
            // The point comes last, and only once.
            if marks.scored.is_some() {
                let kind = if c.peek() == Some(b'+') { Duplicate } else { NotCanonical };
                return Err(Cursor::error_at(at, kind));
            }
            match c.peek() {
                Some(b'x') => {
                    c.advance(1);
                    let (tile, used) =
                        board.parse_tile_prefix(c.rest()).ok_or(c.error(UnknownTile))?;
                    c.advance(used);
                    match marks.fell().last() {
                        Some(&last) if last == tile => return Err(Cursor::error_at(at, Duplicate)),
                        Some(&last) if last > tile => {
                            return Err(Cursor::error_at(at, NotCanonical));
                        }
                        _ => {}
                    }
                    if !marks.fell.push(tile) {
                        return Err(Cursor::error_at(at, TooMany));
                    }
                }
                Some(b'+') => {
                    c.advance(1);
                    marks.scored = Some(match c.peek() {
                        Some(b'A') => Side::Athens,
                        Some(b'S') => Side::Sparta,
                        _ => return Err(c.error(Expected("side"))),
                    });
                    c.advance(1);
                }
                _ => return Err(c.error(Expected("mark"))),
            }
        }
        Ok(marks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::ParseErrorKind::{
        Duplicate, Expected, NotCanonical, TooMany, UnknownTile,
    };

    fn parse(text: &str) -> Result<Marks, ParseError> {
        Ruleset::default().parse(text)
    }

    fn error(at: usize, kind: ParseErrorKind) -> Result<Marks, ParseError> {
        Err(ParseError { at, kind })
    }

    #[test]
    fn canonical_marks_round_trip() {
        let rules = Ruleset::default();
        for text in ["", "xe5", "xe5 xe6", "xf5 xe6", "+A", "+S", "xc4 +A", "xf5 xf6 +S"] {
            let marks = parse(text).unwrap_or_else(|e| panic!("{text:?}: {e:?}"));
            assert_eq!(rules.show(&marks).to_string(), text);
            assert_eq!(marks.is_empty(), text.is_empty(), "{text:?}");
        }
        let marks = parse("xf5 xf6 +S").unwrap();
        let tile = |name: &str| rules.board().parse_tile(name).unwrap();
        assert_eq!(marks.fell(), [tile("f5"), tile("f6")]);
        assert_eq!(marks.scored(), Some(Side::Sparta));
        assert_eq!(parse("+A").unwrap().fell(), []);
        assert_eq!(parse("xe5").unwrap().scored(), None);
    }

    #[test]
    fn anything_else_is_refused_where_it_goes_wrong() {
        // Each mark is `x` and a tile, or `+` and a side, with one space between marks.
        assert_eq!(parse("e5"), error(0, Expected("mark")));
        assert_eq!(parse(" xe5"), error(0, Expected("mark")));
        assert_eq!(parse("xe5 "), error(4, Expected("mark")));
        assert_eq!(parse("xe5  xe6"), error(4, Expected("mark")));
        assert_eq!(parse("xe5xe6"), error(3, Expected("space")));
        assert_eq!(parse("x"), error(1, UnknownTile));
        assert_eq!(parse("xa9"), error(1, UnknownTile), "a9 is not on the board");
        assert_eq!(parse("+"), error(1, Expected("side")));
        assert_eq!(parse("+X"), error(1, Expected("side")));
        assert_eq!(parse("+AS"), error(2, Expected("space")));
        // The falls in tile order, each once, and the point last and once.
        assert_eq!(parse("xe6 xe5"), error(4, NotCanonical));
        assert_eq!(parse("xe6 xf5"), error(4, NotCanonical), "rank before file");
        assert_eq!(parse("xe5 xe5"), error(4, Duplicate));
        assert_eq!(parse("+A xe5"), error(3, NotCanonical));
        assert_eq!(parse("+A +S"), error(3, Duplicate));
        assert_eq!(parse("+A +A"), error(3, Duplicate));
    }

    #[test]
    fn no_more_falls_than_a_list_holds() {
        // Every board tile in tile order: more than the 32 pieces the largest ruleset puts on it.
        let rules = Ruleset::default();
        let board = rules.board();
        let names: Vec<String> = board.tiles().map(|t| format!("x{}", board.name(t))).collect();
        let fits = names[..2 * MAX_PIECES].join(" ");
        assert_eq!(parse(&fits).map(|m| m.fell().len()), Ok(2 * MAX_PIECES));
        let over = names[..=2 * MAX_PIECES].join(" ");
        assert_eq!(parse(&over), error(fits.len() + 1, TooMany));
    }
}
