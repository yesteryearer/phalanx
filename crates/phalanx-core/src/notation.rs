//! Text notation (spec 5): the [`Notation`] trait, its display adapter and parse errors.

use core::fmt;

use crate::ruleset::Ruleset;

/// A value with a canonical text form under a ruleset (spec 5).
pub trait Notation: Sized {
    /// Writes the canonical text.
    ///
    /// # Errors
    /// Only when the formatter fails.
    fn write(&self, rules: &Ruleset, out: &mut fmt::Formatter<'_>) -> fmt::Result;

    /// Parses canonical text. Anything else, including non-canonical spellings, is an error.
    ///
    /// # Errors
    /// Where and why the text is not canonical notation for this ruleset.
    fn parse(rules: &Ruleset, text: &str) -> Result<Self, ParseError>;
}

/// Where parsing stopped, as a byte offset into the text, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The byte offset.
    pub at: usize,
    /// Why.
    pub kind: ParseErrorKind,
}

/// Why parsing failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// Something else was expected here: the name says what.
    Expected(&'static str),
    /// A tile name that is not on this board.
    UnknownTile,
    /// A number outside its allowed range.
    OutOfRange,
    /// The same tile or striker twice.
    Duplicate,
    /// Valid content that is not written in canonical form.
    NotCanonical,
    /// Parts that contradict each other or the rules.
    Inconsistent,
    /// More entries than the rules allow.
    TooMany,
    /// A step to a tile that is neither a neighbour nor two tiles away.
    OutOfReach,
}

/// Displays a value in notation; see [`Ruleset::show`].
pub struct Shown<'a, T> {
    rules: &'a Ruleset,
    value: &'a T,
}

impl<T: Notation> fmt::Display for Shown<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.write(self.rules, f)
    }
}

impl Ruleset {
    /// The value in notation, for display.
    pub fn show<'a, T: Notation>(&'a self, value: &'a T) -> Shown<'a, T> {
        Shown { rules: self, value }
    }

    /// Parses canonical notation.
    ///
    /// # Errors
    /// Where and why the text is not canonical notation for this ruleset.
    pub fn parse<T: Notation>(&self, text: &str) -> Result<T, ParseError> {
        T::parse(self, text)
    }
}
