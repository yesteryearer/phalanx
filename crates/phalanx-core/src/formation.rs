//! Formations (spec 3.3): the walls friends form side by side, and the support of the ranks behind.

use crate::board::{Board, Tile};
use crate::hex::{Group, Slot};
use crate::ruleset::Ruleset;
use crate::state::{Piece, Side, State};
use crate::symmetry::{Sym, Symmetric};

/// Whether two adjacent friends form a wall (spec 3.3), from the slot each occupies around the other:
/// each must have the other on the flank facing it.
pub(crate) const fn wall(mine: Slot, theirs: Slot) -> bool {
    use Slot::{FrontLeft, FrontRight, Left, Right};
    matches!(
        (mine, theirs),
        (Right | FrontRight, Left | FrontLeft) | (Left | FrontLeft, Right | FrontRight)
    )
}

/// A wall: two adjacent friends, each with the other on the flank facing it, left member first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WallLink {
    /// The member with the other on its right flank.
    pub left: Tile,
    /// The member on its right.
    pub right: Tile,
}

/// A friend in one of a piece's rear tiles that has the piece in one of its front tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Support {
    /// The friend behind.
    pub supporter: Tile,
    /// The piece it supports.
    pub supported: Tile,
}

impl Symmetric for WallLink {
    fn map(&self, g: Sym, board: &Board) -> WallLink {
        let [left, right] = [self.left, self.right].map(|t| t.map(g, board));
        // The mirror swaps left and right, so the other member now leads.
        if g.mirror() { WallLink { left: right, right: left } } else { WallLink { left, right } }
    }
}

impl Symmetric for Support {
    fn map(&self, g: Sym, board: &Board) -> Support {
        // Rear-left and rear-right both support, so no symmetry swaps the two.
        Support { supporter: self.supporter.map(g, board), supported: self.supported.map(g, board) }
    }
}

impl Ruleset {
    /// Every wall on the board, once each, left member first (spec 3.3). Athens' walls come first,
    /// each side's in its left members' tile order.
    pub fn walls<'a>(&'a self, s: &'a State) -> impl Iterator<Item = WallLink> + 'a {
        // Every wall has exactly one left member, so looking only along right flanks finds each once.
        Side::BOTH.into_iter().flat_map(move |side| {
            s.pieces(side).iter().flat_map(move |&p| {
                [Slot::Right, Slot::FrontRight].into_iter().filter_map(move |slot| {
                    self.wall_partner(s, side, p, slot)
                        .map(|right| WallLink { left: p.tile, right })
                })
            })
        })
    }

    /// Every support on the board (spec 3.3). Athens' come first; each side's in the supported pieces'
    /// tile order, the rear-right supporter before the rear-left one.
    pub fn supports<'a>(&'a self, s: &'a State) -> impl Iterator<Item = Support> + 'a {
        Side::BOTH.into_iter().flat_map(move |side| {
            s.pieces(side).iter().flat_map(move |&p| {
                self.supporters(s, side, p)
                    .into_iter()
                    .flatten()
                    .map(move |o| Support { supporter: o.tile, supported: p.tile })
            })
        })
    }

    /// The friend in the piece's `slot`, if the two form a wall.
    fn wall_partner(&self, s: &State, side: Side, p: Piece, slot: Slot) -> Option<Tile> {
        let dir = p.facing.dir_of(slot);
        let tile = self.board().neighbour(p.tile, dir)?;
        let (their_side, o) = s.piece_at(tile)?;
        (their_side == side && wall(slot, o.facing.slot_of(dir.opposite()))).then_some(tile)
    }

    /// The piece's supporters, rear-right then rear-left: friends in its rear tiles that have it in a
    /// front tile.
    fn supporters(&self, s: &State, side: Side, p: Piece) -> [Option<Piece>; 2] {
        [Slot::RearRight, Slot::RearLeft].map(|slot| {
            let dir = p.facing.dir_of(slot);
            let (their_side, o) = s.piece_at(self.board().neighbour(p.tile, dir)?)?;
            let faces = o.facing.slot_of(dir.opposite()).group() == Group::Front;
            (their_side == side && faces).then_some(o)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::{Dir, Facing};
    use crate::ruleset::Params;

    /// The demo's own formulation (spec/explorations/v2-breadth-depth.html, `wall()`): with b in
    /// direction k from a, each faces the forward corner k, or turns one corner in toward the other; or
    /// both do the same about the opposite corner.
    fn demo_wall(k: u8, fa: u8, fb: u8) -> bool {
        let right = fa == k || fa == (k + 1) % 6;
        let right_b = fb == k || fb == (k + 5) % 6;
        let far = (k + 3) % 6;
        let left = fa == far || fa == (far + 5) % 6;
        let left_b = fb == far || fb == (far + 1) % 6;
        (right && right_b) || (left && left_b)
    }

    #[test]
    fn a_wall_is_each_on_the_others_flank() {
        let mut walls = [0; 6];
        for k in 0..6 {
            for (fa, fb) in (0..6).flat_map(|fa| (0..6).map(move |fb| (fa, fb))) {
                let d = Dir::new(k);
                let (mine, theirs) =
                    (Facing::new(fa).slot_of(d), Facing::new(fb).slot_of(d.opposite()));
                assert_eq!(
                    wall(mine, theirs),
                    demo_wall(k, fa, fb),
                    "direction {k}, facings {fa} {fb}"
                );
                assert_eq!(wall(mine, theirs), wall(theirs, mine), "a wall is mutual");
                if wall(mine, theirs) {
                    walls[usize::from(k)] += 1;
                    let right = |s| matches!(s, Slot::Right | Slot::FrontRight);
                    assert!(right(mine) != right(theirs), "exactly one left member");
                }
            }
        }
        assert_eq!(walls, [8; 6], "8 of the 36 facing pairs in every direction: 48 of 216");
    }

    fn rules() -> Ruleset {
        Ruleset::new(Params { pieces_per_side: 11, ..Params::default() }).unwrap()
    }

    fn walls_of(ppn: &str) -> Vec<String> {
        let rules = rules();
        let s: State = rules.parse(ppn).expect("position");
        let b = rules.board();
        rules.walls(&s).map(|w| format!("{}-{}", b.name(w.left), b.name(w.right))).collect()
    }

    fn supports_of(ppn: &str) -> Vec<String> {
        let rules = rules();
        let s: State = rules.parse(ppn).expect("position");
        let b = rules.board();
        rules
            .supports(&s)
            .map(|u| format!("{}>{}", b.name(u.supporter), b.name(u.supported)))
            .collect()
    }

    #[test]
    fn walls_of_the_six_a_side_start() {
        assert_eq!(
            walls_of(
                "A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4"
            ),
            [
                "a2-b2", "b2-c2", "c2-d2", "d2-e2", "e2-f2", "e8-d8", "f8-e8", "g8-f8", "h8-g8",
                "i8-h8"
            ]
        );
    }

    /// Each position has a lone Spartan far off on e9, since a live position needs both armies.
    #[test]
    fn walls_hold_facing_alike_or_turned_in() {
        assert_eq!(walls_of("A M 1 0-0 AHe5N4 AHf5N4 SHe9S4"), ["e5-f5"], "facing alike");
        assert_eq!(walls_of("A M 1 0-0 AHe5N4 AHf5NW4 SHe9S4"), ["e5-f5"], "one turned in");
        assert_eq!(
            walls_of("A M 1 0-0 AHe5NE4 AHf5NW4 SHe9S4"),
            ["e5-f5"],
            "both turned in: a concave pair"
        );
        assert!(walls_of("A M 1 0-0 AHe5N4 AHf5NE4 SHe9S4").is_empty(), "one turned away");
        assert!(
            walls_of("A M 1 0-0 AHe5NW4 AHf5NE4 SHe9S4").is_empty(),
            "both turned away: a convex pair"
        );
        assert!(walls_of("A M 1 0-0 AHe5N4 SHf5N4").is_empty(), "an enemy is never a partner");
        assert_eq!(
            walls_of("A M 1 0-0 AHe5S4 AHf5S4 SHe9S4"),
            ["f5-e5"],
            "facing S, f5 has e5 on its right"
        );
    }

    #[test]
    fn every_wall_of_a_triangle_is_drawn() {
        // e5 has both e4 and f5 on its right flank, and e4 has f5 on its own: three walls.
        assert_eq!(
            walls_of("A M 1 0-0 AHe4N4 AHe5NE4 AHf5NW4 SHe9S4"),
            ["e4-f5", "e5-e4", "e5-f5"]
        );
    }

    #[test]
    fn supports_of_the_start() {
        let rules = rules();
        let start = rules.show(&rules.initial()).to_string();
        assert_eq!(
            supports_of(&start),
            [
                "a1>a2", "b1>b2", "a1>b2", "c1>c2", "b1>c2", "d1>d2", "c1>d2", "e1>e2", "d1>e2",
                "e1>f2", "e9>d8", "e9>e8", "f9>e8", "f9>f8", "g9>f8", "g9>g8", "h9>g8", "h9>h8",
                "i9>h8", "i9>i8"
            ]
        );
    }

    #[test]
    fn a_supporter_must_face_the_piece() {
        assert_eq!(
            supports_of("A M 1 0-0 AHd4N4 AHe4NW4 AHe5N4 SHe6S4"),
            ["e4>e5", "d4>e5"],
            "turned in"
        );
        assert_eq!(supports_of("A M 1 0-0 AHd4N4 AHe4NE4 AHe5N4 SHe6S4"), ["d4>e5"], "turned away");
        assert!(supports_of("A M 1 0-0 AHe5N4 SHe4N4").is_empty(), "an enemy never supports");
        assert!(
            supports_of("A M 1 0-0 AHe5N4 AHe6S4 SHe9S4").is_empty(),
            "a friend in front does not"
        );
    }

    #[test]
    fn symmetries_move_links_and_supports() {
        let b = rules().board().clone();
        let t = |n: &str| b.parse_tile(n).unwrap();
        let r1 = Sym::new(1, false);
        // The a2-b2 link at the start: a sixth of a turn gives b6-b5 facing NE; the mirror sends a2 to
        // f2 and b2 to e2, and e2 is now the left member.
        let link = WallLink { left: t("a2"), right: t("b2") };
        assert_eq!(link.map(r1, &b), WallLink { left: t("b6"), right: t("b5") });
        assert_eq!(link.map(Sym::MIRROR, &b), WallLink { left: t("e2"), right: t("f2") });
        let support = Support { supporter: t("a1"), supported: t("b2") };
        assert_eq!(
            support.map(Sym::MIRROR, &b),
            Support { supporter: t("e1"), supported: t("e2") }
        );
        assert_eq!(support.map(r1, &b), Support { supporter: t("a5"), supported: t("b5") });
    }
}

#[cfg(test)]
mod laws {
    use proptest::prelude::*;

    use super::*;
    use crate::testing::arb_state;

    proptest! {
        #[test]
        fn walls_and_supports_commute_with_every_symmetry(s in arb_state()) {
            let rules = Ruleset::default();
            let board = rules.board();
            for g in Sym::ALL {
                let image = s.map(g, board);
                let mut walls: Vec<WallLink> = rules.walls(&s).map(|w| w.map(g, board)).collect();
                let mut direct: Vec<WallLink> = rules.walls(&image).collect();
                walls.sort_unstable_by_key(|w| (w.left, w.right));
                direct.sort_unstable_by_key(|w| (w.left, w.right));
                prop_assert_eq!(walls, direct, "walls, {:?}", g);
                let mut supports: Vec<Support> = rules.supports(&s).map(|u| u.map(g, board)).collect();
                let mut direct: Vec<Support> = rules.supports(&image).collect();
                supports.sort_unstable_by_key(|u| (u.supporter, u.supported));
                direct.sort_unstable_by_key(|u| (u.supporter, u.supported));
                prop_assert_eq!(supports, direct, "supports, {:?}", g);
            }
        }
    }
}
