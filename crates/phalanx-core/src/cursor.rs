//! A byte cursor for the strict notation parsers: it knows where it is, so every error names its offset.

use crate::notation::{ParseError, ParseErrorKind};

pub(crate) struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(text: &'a str) -> Cursor<'a> {
        Cursor { bytes: text.as_bytes(), at: 0 }
    }

    /// The current byte offset.
    pub(crate) fn at(&self) -> usize {
        self.at
    }

    /// The bytes not yet consumed.
    pub(crate) fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or(&[])
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.rest().first().copied()
    }

    pub(crate) fn is_done(&self) -> bool {
        self.rest().is_empty()
    }

    pub(crate) fn error(&self, kind: ParseErrorKind) -> ParseError {
        ParseError { at: self.at, kind }
    }

    pub(crate) fn error_at(at: usize, kind: ParseErrorKind) -> ParseError {
        ParseError { at, kind }
    }

    pub(crate) fn advance(&mut self, n: usize) {
        self.at = (self.at + n).min(self.bytes.len());
    }

    /// Consumes `byte` if it comes next.
    pub(crate) fn eat(&mut self, byte: u8) -> bool {
        let hit = self.peek() == Some(byte);
        if hit {
            self.advance(1);
        }
        hit
    }

    /// Requires `byte` next, or reports `Expected(what)`.
    pub(crate) fn expect(&mut self, byte: u8, what: &'static str) -> Result<(), ParseError> {
        if self.eat(byte) { Ok(()) } else { Err(self.error(ParseErrorKind::Expected(what))) }
    }

    /// Reads a decimal number with no leading zeros (a lone `0` is fine). Up to five digits.
    pub(crate) fn number(&mut self, what: &'static str) -> Result<u32, ParseError> {
        let start = self.at;
        let digits = self.rest().iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 {
            return Err(self.error(ParseErrorKind::Expected(what)));
        }
        if digits > 5 {
            return Err(self.error(ParseErrorKind::OutOfRange));
        }
        let text = &self.rest()[..digits];
        if digits > 1 && text[0] == b'0' {
            return Err(Cursor::error_at(start, ParseErrorKind::NotCanonical));
        }
        self.advance(digits);
        Ok(text.iter().fold(0, |n, &d| n * 10 + u32::from(d - b'0')))
    }
}
