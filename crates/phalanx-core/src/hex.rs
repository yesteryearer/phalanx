//! Directions, facings, the six slots around a piece, and the twelve tiles two away (spec 3.1–3.2,
//! 10.2).
//!
//! Everything here is arithmetic modulo 6. A neighbour in direction `k` of a piece facing `f` sits in
//! slot `(k − f) mod 6`, and that single relation defines front, side and rear.

/// One of the six neighbour directions, indexed clockwise from east (spec 3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[must_use]
pub struct Dir(u8);

/// One of the six corner facings, indexed clockwise from straight up (spec 3.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[must_use]
pub struct Facing(u8);

/// One of the twelve tiles two away from a tile, indexed clockwise from east, 30° apart (spec 10.2).
/// Bearing `2k` is two steps in direction `k`; bearing `2k + 1` lies between directions `k` and `k + 1`,
/// one step in each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[must_use]
pub struct Bearing(u8);

/// Where a neighbour sits relative to a piece's facing. The discriminant is `(k − f) mod 6`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slot {
    /// The side tile on the piece's right.
    Right = 0,
    /// The rear tile on the right.
    RearRight = 1,
    /// The rear tile on the left.
    RearLeft = 2,
    /// The side tile on the piece's left.
    Left = 3,
    /// The front tile on the left of the faced corner.
    FrontLeft = 4,
    /// The front tile on the right of the faced corner.
    FrontRight = 5,
}

/// The part of a piece a strike lands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    /// Either front tile.
    #[default]
    Front,
    /// Either side tile.
    Side,
    /// Either rear tile.
    Rear,
}

impl Dir {
    /// All six directions in index order.
    pub const ALL: [Dir; 6] = [Dir(0), Dir(1), Dir(2), Dir(3), Dir(4), Dir(5)];

    /// The direction with index `k`, reduced modulo 6.
    pub const fn new(k: u8) -> Dir {
        Dir(k % 6)
    }

    /// The index, 0..6.
    pub const fn index(self) -> u8 {
        self.0
    }

    /// The axial change `(dq, dr)` for one step in this direction.
    pub const fn delta(self) -> (i8, i8) {
        const DELTAS: [(i8, i8); 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];
        DELTAS[self.0 as usize]
    }

    /// The opposite direction.
    pub const fn opposite(self) -> Dir {
        Dir((self.0 + 3) % 6)
    }

    /// The facings allowed after stepping in this direction, in index order: exactly those that do not
    /// have the tile the piece came from in front of them. For direction `k` these are `k..=k+3`.
    pub const fn step_facings(self) -> [Facing; 4] {
        let mut out = [Facing(0); 4];
        let (mut f, mut n) = (0, 0);
        while f < 6 {
            if (f + 6 - self.0) % 6 < 4 {
                out[n] = Facing(f);
                n += 1;
            }
            f += 1;
        }
        out
    }
}

impl Bearing {
    /// All twelve bearings in index order.
    pub const ALL: [Bearing; 12] = {
        let mut all = [Bearing(0); 12];
        let mut b = 0;
        while b < 12 {
            all[b as usize] = Bearing(b);
            b += 1;
        }
        all
    };

    /// The bearing with index `b`, reduced modulo 12.
    pub const fn new(b: u8) -> Bearing {
        Bearing(b % 12)
    }

    /// The index, 0..12.
    pub const fn index(self) -> u8 {
        self.0
    }

    /// The axial change `(dq, dr)` to the tile two away: a step in direction `b / 2`, then one in
    /// direction `b / 2` rounded up.
    pub const fn delta(self) -> (i8, i8) {
        let (q1, r1) = Dir::new(self.0 / 2).delta();
        let (q2, r2) = Dir::new(self.0.div_ceil(2)).delta();
        (q1 + q2, r1 + r2)
    }
}

impl Facing {
    /// Up.
    pub const N: Facing = Facing(0);
    /// Up-right.
    pub const NE: Facing = Facing(1);
    /// Down-right.
    pub const SE: Facing = Facing(2);
    /// Down.
    pub const S: Facing = Facing(3);
    /// Down-left.
    pub const SW: Facing = Facing(4);
    /// Up-left.
    pub const NW: Facing = Facing(5);
    /// All six facings in index order.
    pub const ALL: [Facing; 6] = [Facing(0), Facing(1), Facing(2), Facing(3), Facing(4), Facing(5)];

    const CODES: [&'static str; 6] = ["N", "NE", "SE", "S", "SW", "NW"];

    /// The facing with index `f`, reduced modulo 6.
    pub const fn new(f: u8) -> Facing {
        Facing(f % 6)
    }

    /// The index, 0..6.
    pub const fn index(self) -> u8 {
        self.0
    }

    /// The slot that the neighbour in direction `d` occupies for this facing.
    pub const fn slot_of(self, d: Dir) -> Slot {
        Slot::from_index((d.0 + 6 - self.0) % 6)
    }

    /// The direction of the neighbour in slot `s` for this facing.
    pub const fn dir_of(self, s: Slot) -> Dir {
        Dir((self.0 + s as u8) % 6)
    }

    /// The directions of the two front tiles: front-left, then front-right.
    pub const fn front_dirs(self) -> [Dir; 2] {
        [self.dir_of(Slot::FrontLeft), self.dir_of(Slot::FrontRight)]
    }

    /// The notation code: `N NE SE S SW NW`.
    pub const fn code(self) -> &'static str {
        Self::CODES[self.0 as usize]
    }

    /// The facing for a notation code, if it is one.
    pub fn from_code(code: &str) -> Option<Facing> {
        Self::ALL.into_iter().find(|f| f.code() == code)
    }
}

impl Slot {
    /// All six slots in index order.
    pub const ALL: [Slot; 6] = [
        Slot::Right,
        Slot::RearRight,
        Slot::RearLeft,
        Slot::Left,
        Slot::FrontLeft,
        Slot::FrontRight,
    ];

    /// The slot with index `j`, reduced modulo 6.
    pub const fn from_index(j: u8) -> Slot {
        Self::ALL[(j % 6) as usize]
    }

    /// The index, `(k − f) mod 6`.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// The group this slot belongs to.
    pub const fn group(self) -> Group {
        match self {
            Slot::FrontLeft | Slot::FrontRight => Group::Front,
            Slot::Right | Slot::Left => Group::Side,
            Slot::RearRight | Slot::RearLeft => Group::Rear,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_of_a_piece_facing_north() {
        let n = Facing::N;
        assert_eq!(n.slot_of(Dir::new(4)), Slot::FrontLeft);
        assert_eq!(n.slot_of(Dir::new(5)), Slot::FrontRight);
        assert_eq!(n.slot_of(Dir::new(0)), Slot::Right);
        assert_eq!(n.slot_of(Dir::new(3)), Slot::Left);
        assert_eq!(n.slot_of(Dir::new(1)), Slot::RearRight);
        assert_eq!(n.slot_of(Dir::new(2)), Slot::RearLeft);
        assert_eq!(n.front_dirs(), [Dir::new(4), Dir::new(5)]);
    }

    #[test]
    fn front_left_of_a_piece_facing_south_is_down_right() {
        assert_eq!(Facing::S.dir_of(Slot::FrontLeft), Dir::new(1));
        assert_eq!(Facing::S.front_dirs(), [Dir::new(1), Dir::new(2)]);
    }

    #[test]
    fn facings_after_a_step_match_the_spec_examples() {
        // Spec 3.9: a hoplite facing N on g5 steps up-left to g6 or up-right to h6.
        assert_eq!(Dir::new(4).step_facings(), [Facing::N, Facing::NE, Facing::SW, Facing::NW]);
        assert_eq!(Dir::new(5).step_facings(), [Facing::N, Facing::NE, Facing::SE, Facing::NW]);
    }

    #[test]
    fn deltas_and_opposites() {
        let deltas: Vec<(i8, i8)> = Dir::ALL.iter().map(|d| d.delta()).collect();
        assert_eq!(deltas, [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)]);
        for d in Dir::ALL {
            let (a, b) = d.delta();
            assert_eq!(d.opposite().delta(), (-a, -b));
        }
    }

    #[test]
    fn bearings_name_the_twelve_tiles_two_away() {
        let deltas: Vec<(i8, i8)> = Bearing::ALL.iter().map(|b| b.delta()).collect();
        assert_eq!(
            deltas,
            [
                (2, 0),
                (1, 1),
                (0, 2),
                (-1, 2),
                (-2, 2),
                (-2, 1),
                (-2, 0),
                (-1, -1),
                (0, -2),
                (1, -2),
                (2, -2),
                (2, -1)
            ]
        );
        for (b, (dq, dr)) in Bearing::ALL.into_iter().zip(deltas) {
            assert_eq!(dq.abs().max(dr.abs()).max((dq + dr).abs()), 2, "{b:?} is two away");
            // An even bearing is two steps one way; an odd one is a step either side of it.
            let (first, second) = (Dir::new(b.index() / 2), Dir::new(b.index().div_ceil(2)));
            let ((q1, r1), (q2, r2)) = (first.delta(), second.delta());
            assert_eq!((q1 + q2, r1 + r2), (dq, dr), "{b:?}");
        }
        assert_eq!(Bearing::new(13), Bearing::new(1));
        assert_eq!(Bearing::new(11).index(), 11);
    }

    #[test]
    fn groups() {
        use Group::{Front, Rear, Side};
        let groups: Vec<Group> = Slot::ALL.iter().map(|s| s.group()).collect();
        assert_eq!(groups, [Side, Rear, Rear, Side, Front, Front]);
    }

    #[test]
    fn facing_codes() {
        for (f, code) in Facing::ALL.iter().zip(["N", "NE", "SE", "S", "SW", "NW"]) {
            assert_eq!(f.code(), code);
            assert_eq!(Facing::from_code(code), Some(*f));
        }
        for bad in ["", "n", "E", "NNE", "N ", "SS"] {
            assert_eq!(Facing::from_code(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn laws_over_every_facing_and_direction() {
        for f in 0..6u8 {
            for k in 0..6u8 {
                let (f0, k0) = (Facing::new(f), Dir::new(k));
                // Turning the piece and the neighbour together keeps the slot.
                assert_eq!(Facing::new(f + 1).slot_of(Dir::new(k + 1)), f0.slot_of(k0));
                // dir_of undoes slot_of.
                assert_eq!(f0.dir_of(f0.slot_of(k0)), k0);
            }
        }
        for k in Dir::ALL {
            // The spec's definition: facings without the origin tile among their front tiles.
            let allowed: Vec<Facing> = Facing::ALL
                .into_iter()
                .filter(|f| !f.front_dirs().contains(&k.opposite()))
                .collect();
            assert_eq!(k.step_facings().to_vec(), allowed);
        }
        for f in Facing::ALL {
            // Spec 3.6: the facing a piece already had is legal after any step, front or side.
            for d in Dir::ALL.into_iter().filter(|&d| f.slot_of(d).group() != Group::Rear) {
                assert!(d.step_facings().contains(&f), "keeping the facing is always legal");
            }
        }
    }
}
