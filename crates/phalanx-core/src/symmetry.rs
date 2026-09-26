//! The twelve symmetries of the hexagonal board (spec 3.10, 10.3).
//!
//! A symmetry is a rotation by a multiple of 60° clockwise, optionally followed by the left–right
//! mirror. The rules are equivariant under all twelve, which the property tests check for every type
//! that implements [`Symmetric`].

use crate::board::{Board, Tile};
use crate::hex::{Bearing, Dir, Facing, Slot};

/// One of the twelve symmetries: rotate by `rot` × 60° clockwise, then mirror left–right if `mirror`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct Sym {
    rot: u8,
    mirror: bool,
}

/// A value that the board's symmetries act on.
pub trait Symmetric {
    /// The value mapped through `g` on `board`.
    #[must_use]
    fn map(&self, g: Sym, board: &Board) -> Self;
}

impl Sym {
    /// The identity.
    pub const IDENTITY: Sym = Sym { rot: 0, mirror: false };
    /// The half turn, which maps Athens' starting position onto Sparta's.
    pub const ROT180: Sym = Sym { rot: 3, mirror: false };
    /// The left–right mirror.
    pub const MIRROR: Sym = Sym { rot: 0, mirror: true };
    /// All twelve symmetries: the six rotations, then the six rotations followed by the mirror.
    pub const ALL: [Sym; 12] = [
        Sym::new(0, false),
        Sym::new(1, false),
        Sym::new(2, false),
        Sym::new(3, false),
        Sym::new(4, false),
        Sym::new(5, false),
        Sym::new(0, true),
        Sym::new(1, true),
        Sym::new(2, true),
        Sym::new(3, true),
        Sym::new(4, true),
        Sym::new(5, true),
    ];

    /// Rotate by `rot` × 60° clockwise (reduced modulo 6), then mirror if `mirror`.
    pub const fn new(rot: u8, mirror: bool) -> Sym {
        Sym { rot: rot % 6, mirror }
    }

    /// The rotation, in sixths of a turn clockwise.
    pub const fn rot(self) -> u8 {
        self.rot
    }

    /// Whether the mirror follows the rotation.
    pub const fn mirror(self) -> bool {
        self.mirror
    }

    /// The symmetry that applies `self` first and `next` second.
    pub const fn then(self, next: Sym) -> Sym {
        // Every symmetry is mirror^m after rotation^k, and a rotation after the mirror equals the
        // mirror after the opposite rotation, so composing just adds or subtracts rotations.
        if self.mirror {
            Sym { rot: (self.rot + 6 - next.rot) % 6, mirror: !next.mirror }
        } else {
            Sym { rot: (self.rot + next.rot) % 6, mirror: next.mirror }
        }
    }

    /// The symmetry that undoes `self`.
    pub const fn inverse(self) -> Sym {
        if self.mirror { self } else { Sym { rot: (6 - self.rot) % 6, mirror: false } }
    }

    /// Maps axial coordinates: each sixth of a turn sends `(q, r)` to `(−r, q + r)`, and the mirror
    /// sends it to `(−q − r, r)`. Board coordinates never exceed ±8, so the arithmetic cannot overflow.
    pub(crate) const fn axial(self, q: i8, r: i8) -> (i8, i8) {
        let (mut q, mut r) = (q, r);
        let mut i = 0;
        while i < self.rot {
            (q, r) = (r.wrapping_neg(), q.wrapping_add(r));
            i += 1;
        }
        if self.mirror { (q.wrapping_neg().wrapping_sub(r), r) } else { (q, r) }
    }

    /// Maps a direction: a rotation adds `rot`; the mirror sends `k` to `3 − k`.
    pub const fn dir(self, d: Dir) -> Dir {
        let k = (d.index() + self.rot) % 6;
        Dir::new(if self.mirror { (9 - k) % 6 } else { k })
    }

    /// Maps a facing: a rotation adds `rot`; the mirror sends `f` to `−f`, fixing N and S.
    pub const fn facing(self, f: Facing) -> Facing {
        let x = (f.index() + self.rot) % 6;
        Facing::new(if self.mirror { (6 - x) % 6 } else { x })
    }

    /// Maps a bearing: a rotation adds `2 × rot`; the mirror sends `b` to `6 − b` (spec 10.3).
    pub const fn bearing(self, b: Bearing) -> Bearing {
        let x = (b.index() + 2 * self.rot) % 12;
        Bearing::new(if self.mirror { (18 - x) % 12 } else { x })
    }

    /// Maps a slot: rotations fix it; the mirror swaps left and right, sending `j` to `3 − j`.
    pub const fn slot(self, s: Slot) -> Slot {
        if self.mirror { Slot::from_index((9 - s.index()) % 6) } else { s }
    }
}

impl Symmetric for Tile {
    fn map(&self, g: Sym, board: &Board) -> Tile {
        board
            .coords(*self)
            .and_then(|(q, r)| {
                let (q, r) = g.axial(q, r);
                board.tile(q, r)
            })
            .unwrap_or(*self)
    }
}

impl Symmetric for Dir {
    fn map(&self, g: Sym, _: &Board) -> Dir {
        g.dir(*self)
    }
}

impl Symmetric for Bearing {
    fn map(&self, g: Sym, _: &Board) -> Bearing {
        g.bearing(*self)
    }
}

impl Symmetric for Facing {
    fn map(&self, g: Sym, _: &Board) -> Facing {
        g.facing(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R1: Sym = Sym::new(1, false);

    fn tile(b: &Board, name: &str) -> Tile {
        b.parse_tile(name).expect("tile name")
    }

    #[test]
    fn named_tiles() {
        let b = Board::new(4);
        let show = |g: Sym, name: &str| b.name(tile(&b, name).map(g, &b)).to_string();
        assert_eq!(show(R1, "e4"), "d4");
        assert_eq!(show(R1, "f5"), "e4");
        assert_eq!(show(Sym::MIRROR, "a2"), "f2");
        assert_eq!(show(Sym::MIRROR, "e5"), "e5");
        assert_eq!(show(Sym::ROT180, "d8"), "f2");
    }

    #[test]
    fn directions_facings_and_slots() {
        for d in Dir::ALL {
            assert_eq!(R1.dir(d), Dir::new(d.index() + 1));
            assert_eq!(Sym::MIRROR.dir(d), Dir::new(9 - d.index()));
        }
        let m = |f: Facing| Sym::MIRROR.facing(f);
        assert_eq!(
            [
                m(Facing::N),
                m(Facing::NE),
                m(Facing::SE),
                m(Facing::S),
                m(Facing::SW),
                m(Facing::NW)
            ],
            [Facing::N, Facing::NW, Facing::SW, Facing::S, Facing::SE, Facing::NE]
        );
        assert_eq!(R1.facing(Facing::NW), Facing::N);
        for s in Slot::ALL {
            assert_eq!(R1.slot(s), s);
            assert_eq!(Sym::MIRROR.slot(s), Slot::from_index(9 - s.index()));
        }
        assert_eq!(Sym::MIRROR.slot(Slot::FrontLeft), Slot::FrontRight);
        assert_eq!(Sym::MIRROR.slot(Slot::Right), Slot::Left);
        let b = Board::new(4);
        assert_eq!(Dir::new(2).map(R1, &b), Dir::new(3));
        assert_eq!(Facing::NW.map(Sym::MIRROR, &b), Facing::NE);
        assert_eq!([Sym::new(7, true).rot(), Sym::ROT180.rot()], [1, 3]);
    }

    #[test]
    fn bearings() {
        let b = |i| Bearing::new(i);
        for i in 0..12 {
            assert_eq!(R1.bearing(b(i)), b(i + 2));
            assert_eq!(Sym::MIRROR.bearing(b(i)), b((18 - i) % 12));
        }
        // Straight up stays up under the mirror; east becomes west.
        assert_eq!(Sym::MIRROR.bearing(b(9)), b(9));
        assert_eq!(Sym::MIRROR.bearing(b(0)), b(6));
        assert_eq!(Sym::ROT180.bearing(b(9)), b(3));
        assert_eq!(b(11).map(Sym::MIRROR, &Board::new(4)), b(7));
    }

    #[test]
    fn group_laws() {
        let distinct: std::collections::HashSet<Sym> = Sym::ALL.into_iter().collect();
        assert_eq!(distinct.len(), 12);
        for g in Sym::ALL {
            assert_eq!(g.then(g.inverse()), Sym::IDENTITY);
            assert_eq!(g.inverse().then(g), Sym::IDENTITY);
            for h in Sym::ALL {
                assert!(Sym::ALL.contains(&g.then(h)));
            }
        }
        let mut r = Sym::IDENTITY;
        for _ in 0..6 {
            r = r.then(R1);
        }
        assert_eq!(r, Sym::IDENTITY);
        assert_eq!(Sym::MIRROR.then(Sym::MIRROR), Sym::IDENTITY);
        // Rotating then mirroring equals mirroring then rotating back.
        assert_eq!(R1.then(Sym::MIRROR), Sym::MIRROR.then(R1.inverse()));
    }

    #[test]
    fn composition_agrees_with_the_maps() {
        let b = Board::new(4);
        for g in Sym::ALL {
            for h in Sym::ALL {
                let gh = g.then(h);
                for t in b.tiles() {
                    assert_eq!(t.map(g, &b).map(h, &b), t.map(gh, &b));
                }
                for f in Facing::ALL {
                    assert_eq!(h.facing(g.facing(f)), gh.facing(f));
                }
                for d in Dir::ALL {
                    assert_eq!(h.dir(g.dir(d)), gh.dir(d));
                }
                for x in Bearing::ALL {
                    assert_eq!(h.bearing(g.bearing(x)), gh.bearing(x));
                }
            }
        }
    }

    #[test]
    fn every_symmetry_permutes_the_tiles_and_respects_neighbours() {
        for radius in 2..=crate::board::MAX_RADIUS {
            let b = Board::new(radius);
            for g in Sym::ALL {
                let mut seen = std::collections::HashSet::new();
                for t in b.tiles() {
                    let gt = t.map(g, &b);
                    assert!(b.contains(gt));
                    assert!(seen.insert(gt), "g maps two tiles onto one");
                    for d in Dir::ALL {
                        assert_eq!(
                            b.neighbour(gt, g.dir(d)),
                            b.neighbour(t, d).map(|n| n.map(g, &b))
                        );
                    }
                    for x in Bearing::ALL {
                        assert_eq!(
                            b.two_away(gt, g.bearing(x)),
                            b.two_away(t, x).map(|n| n.map(g, &b))
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn slots_are_equivariant() {
        for g in Sym::ALL {
            for f in Facing::ALL {
                for s in Slot::ALL {
                    assert_eq!(g.dir(f.dir_of(s)), g.facing(f).dir_of(g.slot(s)));
                }
            }
        }
    }
}
