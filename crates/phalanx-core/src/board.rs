//! The hexagonal board: tiles in canonical order, coordinates, neighbours and names (spec 3.1, 5.1).
//!
//! Every table has 256 entries, so any `u8` tile index is in bounds. A tile that belongs to another
//! board simply has no coordinates or neighbours here and prints as `?`.

use core::fmt;

use crate::hex::{Bearing, Dir};

/// The largest board radius a ruleset may use. Radius 8 has 217 tiles, which fits a `u8` index.
pub(crate) const MAX_RADIUS: u8 = 8;
const NONE: u8 = u8::MAX;
const SPAN: usize = 2 * MAX_RADIUS as usize + 1;

/// A tile, identified by its canonical index: rank ascending, then file ascending (spec 5.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[must_use]
pub struct Tile(u8);

impl Tile {
    /// The canonical index.
    pub const fn index(self) -> u8 {
        self.0
    }
}

/// A board of a given radius, with its coordinate, neighbour and lookup tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    radius: u8,
    count: u8,
    coords: [(i8, i8); 256],
    neighbours: [[u8; 6]; 256],
    two_away: [[u8; 12]; 256],
    lookup: [[u8; SPAN]; SPAN],
}

impl Board {
    /// Builds the board of radius `radius`, which the ruleset has validated to lie in `2..=8`.
    pub(crate) fn new(radius: u8) -> Board {
        let radius = radius.min(MAX_RADIUS);
        let r = i8::try_from(radius).unwrap_or(0);
        let mut board = Board {
            radius,
            count: 0,
            coords: [(0, 0); 256],
            neighbours: [[NONE; 6]; 256],
            two_away: [[NONE; 12]; 256],
            lookup: [[NONE; SPAN]; SPAN],
        };
        // Canonical order: rank ascending (r from R down to -R), then file ascending (q from -R to R).
        for rr in (-r..=r).rev() {
            for q in -r..=r {
                if (q + rr).abs() <= r
                    && let Some(cell) = cell(&mut board.lookup, q, rr)
                {
                    *cell = board.count;
                    board.coords[usize::from(board.count)] = (q, rr);
                    board.count += 1;
                }
            }
        }
        for i in 0..usize::from(board.count) {
            let (q, rr) = board.coords[i];
            for d in Dir::ALL {
                let (dq, dr) = d.delta();
                board.neighbours[i][usize::from(d.index())] = board.raw(q + dq, rr + dr);
            }
            for b in Bearing::ALL {
                let (dq, dr) = b.delta();
                board.two_away[i][usize::from(b.index())] = board.raw(q + dq, rr + dr);
            }
        }
        board
    }

    /// The index at axial `(q, r)`, or `NONE`.
    fn raw(&self, q: i8, r: i8) -> u8 {
        let at = |v: i8| usize::try_from(i16::from(v) + i16::from(MAX_RADIUS)).ok();
        match (at(r), at(q)) {
            (Some(ri), Some(qi)) => {
                self.lookup.get(ri).and_then(|row| row.get(qi)).copied().unwrap_or(NONE)
            }
            _ => NONE,
        }
    }

    /// The radius.
    pub const fn radius(&self) -> u8 {
        self.radius
    }

    /// The number of tiles: `3R² + 3R + 1`.
    pub const fn tile_count(&self) -> u8 {
        self.count
    }

    /// Every tile in canonical order.
    pub fn tiles(&self) -> impl Iterator<Item = Tile> + use<> {
        (0..self.count).map(Tile)
    }

    /// Whether the tile belongs to this board.
    pub const fn contains(&self, t: Tile) -> bool {
        t.0 < self.count
    }

    /// The tile with canonical index `i`, if the board has one.
    pub const fn tile_at(&self, i: u8) -> Option<Tile> {
        if i < self.count { Some(Tile(i)) } else { None }
    }

    /// The tile at axial coordinates `(q, r)`, if it is on the board.
    pub fn tile(&self, q: i8, r: i8) -> Option<Tile> {
        match self.raw(q, r) {
            NONE => None,
            i => Some(Tile(i)),
        }
    }

    /// The axial coordinates of a tile of this board.
    pub fn coords(&self, t: Tile) -> Option<(i8, i8)> {
        self.contains(t).then(|| self.coords[usize::from(t.0)])
    }

    /// The neighbour of `t` in direction `d`, if it is on the board.
    pub fn neighbour(&self, t: Tile, d: Dir) -> Option<Tile> {
        match self.neighbours[usize::from(t.0)][usize::from(d.index())] {
            NONE => None,
            i => Some(Tile(i)),
        }
    }

    /// The tile two away from `t` at bearing `b`, if it is on the board.
    pub fn two_away(&self, t: Tile, b: Bearing) -> Option<Tile> {
        match self.two_away[usize::from(t.0)][usize::from(b.index())] {
            NONE => None,
            i => Some(Tile(i)),
        }
    }

    /// The centre tile.
    pub fn centre(&self) -> Tile {
        Tile(self.raw(0, 0))
    }

    /// The tile's name, for example `e5`. A tile from another board prints as `?`.
    pub fn name(&self, t: Tile) -> impl fmt::Display + '_ {
        TileName { board: self, tile: t }
    }

    /// Parses a whole tile name such as `e5`.
    pub fn parse_tile(&self, text: &str) -> Option<Tile> {
        match self.parse_tile_prefix(text.as_bytes()) {
            Some((t, used)) if used == text.len() => Some(t),
            _ => None,
        }
    }

    /// Parses a tile name at the start of `bytes`, returning the tile and the number of bytes used.
    /// Ranks have no leading zeros; parsing stops at the first byte that is not a digit.
    pub(crate) fn parse_tile_prefix(&self, bytes: &[u8]) -> Option<(Tile, usize)> {
        let (&letter, rest) = bytes.split_first()?;
        let file = letter.checked_sub(b'a')?;
        let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 || digits > 2 || rest[0] == b'0' {
            return None;
        }
        let rank = rest[..digits].iter().fold(0u8, |n, &d| n * 10 + (d - b'0'));
        let r = i8::try_from(self.radius).ok()?;
        let q = i8::try_from(file).ok()? - r;
        let row = r + 1 - i8::try_from(rank).ok()?;
        Some((self.tile(q, row)?, 1 + digits))
    }
}

struct TileName<'a> {
    board: &'a Board,
    tile: Tile,
}

impl fmt::Display for TileName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some((q, r)) = self.board.coords(self.tile) else { return f.write_str("?") };
        let radius = i16::from(self.board.radius);
        let file = u8::try_from(i16::from(q) + radius).map_or('?', |x| char::from(b'a' + x));
        write!(f, "{file}{}", radius + 1 - i16::from(r))
    }
}

/// The lookup cell for axial `(q, r)`, if it is inside the table.
fn cell(lookup: &mut [[u8; SPAN]; SPAN], q: i8, r: i8) -> Option<&mut u8> {
    let at = |v: i8| usize::try_from(i16::from(v) + i16::from(MAX_RADIUS)).ok();
    lookup.get_mut(at(r)?)?.get_mut(at(q)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(b: &Board, name: &str) -> Tile {
        b.parse_tile(name).unwrap_or_else(|| panic!("{name} should parse"))
    }

    #[test]
    fn radius_four_indices_follow_rank_then_file() {
        let b = Board::new(4);
        assert_eq!(b.tile_count(), 61);
        for (name, index) in [
            ("a1", 0),
            ("e1", 4),
            ("a2", 5),
            ("f2", 10),
            ("a5", 26),
            ("e5", 30),
            ("i5", 34),
            ("e9", 56),
            ("i9", 60),
        ] {
            assert_eq!(named(&b, name).index(), index, "{name}");
            assert_eq!(b.name(Tile(index)).to_string(), name);
        }
        assert_eq!(b.centre(), named(&b, "e5"));
        assert_eq!(b.coords(b.centre()), Some((0, 0)));
    }

    #[test]
    fn neighbours_in_direction_order() {
        let b = Board::new(4);
        let around = |name: &str| -> Vec<String> {
            let t = named(&b, name);
            Dir::ALL
                .iter()
                .map(|&d| b.neighbour(t, d).map_or("-".to_string(), |n| b.name(n).to_string()))
                .collect()
        };
        assert_eq!(around("e5"), ["f5", "e4", "d4", "d5", "e6", "f6"]);
        assert_eq!(around("a1"), ["b1", "-", "-", "-", "a2", "b2"]);
    }

    #[test]
    fn tiles_two_away_in_bearing_order() {
        let b = Board::new(4);
        let around = |name: &str| -> Vec<String> {
            let t = named(&b, name);
            Bearing::ALL
                .iter()
                .map(|&x| b.two_away(t, x).map_or("-".to_string(), |n| b.name(n).to_string()))
                .collect()
        };
        assert_eq!(
            around("e5"),
            ["g5", "f4", "e3", "d3", "c3", "c4", "c5", "d6", "e7", "f7", "g7", "g6"]
        );
        assert_eq!(around("a1"), ["c1", "-", "-", "-", "-", "-", "-", "-", "a3", "b3", "c3", "c2"]);
        assert_eq!(b.two_away(Tile(255), Bearing::new(0)), None, "a tile from another board");
    }

    #[test]
    fn other_radii() {
        assert_eq!(Board::new(2).tile_count(), 19);
        let b8 = Board::new(8);
        assert_eq!(b8.tile_count(), 217);
        assert_eq!(b8.name(b8.centre()).to_string(), "i9");
        assert_eq!(b8.tile(8, -8).map(|t| b8.name(t).to_string()), Some("q17".to_string()));
    }

    #[test]
    fn bad_names_do_not_parse() {
        let b = Board::new(4);
        for bad in ["j1", "e0", "e10", "E5", "e05", "", "e", "5", "e5 ", " e5", "e-1"] {
            assert_eq!(b.parse_tile(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn foreign_tiles_print_as_a_question_mark() {
        let b = Board::new(2);
        assert!(!b.contains(Tile(19)));
        assert_eq!(b.name(Tile(19)).to_string(), "?");
        assert_eq!(b.coords(Tile(200)), None);
        assert_eq!(b.neighbour(Tile(255), Dir::new(0)), None);
    }

    #[test]
    fn laws_for_every_radius() {
        for radius in 2..=MAX_RADIUS {
            let b = Board::new(radius);
            let r = i32::from(radius);
            assert_eq!(i32::from(b.tile_count()), 3 * r * r + 3 * r + 1);
            let mut previous: Option<(i8, i8)> = None;
            for t in b.tiles() {
                let (q, rr) = b.coords(t).expect("on board");
                // Canonical order: rank ascending (r descending), then file ascending (q ascending).
                if let Some((pq, pr)) = previous {
                    assert!(rr < pr || (rr == pr && q > pq), "order at {t:?}");
                }
                previous = Some((q, rr));
                assert_eq!(b.tile(q, rr), Some(t));
                assert_eq!(b.parse_tile(&b.name(t).to_string()), Some(t));
                for d in Dir::ALL {
                    if let Some(n) = b.neighbour(t, d) {
                        assert_eq!(b.neighbour(n, d.opposite()), Some(t));
                    }
                }
                for x in Bearing::ALL {
                    let far = b.two_away(t, x);
                    let (dq, dr) = x.delta();
                    assert_eq!(far, b.tile(q + dq, rr + dr), "{t:?} {x:?}");
                    if let Some(n) = far {
                        assert_eq!(b.two_away(n, Bearing::new(x.index() + 6)), Some(t));
                    }
                    // Each path of two steps that stays on the board ends there.
                    let (low, high) = (x.index() / 2, x.index().div_ceil(2));
                    for (first, second) in [(low, high), (high, low)] {
                        if let Some(middle) = b.neighbour(t, Dir::new(first)) {
                            assert_eq!(b.neighbour(middle, Dir::new(second)), far, "{t:?} {x:?}");
                        }
                    }
                }
            }
        }
    }
}
