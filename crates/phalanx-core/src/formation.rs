//! Formations (spec 3.3): the walls friends form side by side, the support of the ranks behind, and the
//! bonuses a piece draws from them and from the centre tile.

use crate::board::{Board, Tile};
use crate::hex::{Group, Slot};
use crate::list::List;
use crate::ruleset::{Ruleset, SupportRule};
use crate::state::{MAX_PIECES, Occupancy, Piece, Side, State};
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

/// A friend in one of a piece's rear tiles that supports it by the ruleset's rule (spec 3.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Support {
    /// The friend behind.
    pub supporter: Tile,
    /// The piece it supports.
    pub supported: Tile,
}

/// A piece's bonuses (spec 3.3): what its chips show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Bonus {
    /// Front armor from breadth, in points.
    pub breadth: u8,
    /// Attack from depth and the centre tile, in half-points.
    pub attack: u8,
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
        let occ = Occupancy::new(s);
        // Each piece is the left member of at most two walls, one along each slot of its right flank.
        let mut found: List<WallLink, { 4 * MAX_PIECES }> = List::new();
        for side in Side::BOTH {
            for &p in s.pieces(side) {
                // Every wall has exactly one left member, so looking only along right flanks finds each
                // once.
                for slot in [Slot::Right, Slot::FrontRight] {
                    if let Some(right) = self.wall_partner(&occ, side, p, slot) {
                        let _ = found.push(WallLink { left: p.tile, right });
                    }
                }
            }
        }
        (0..found.len()).filter_map(move |i| found.as_slice().get(i).copied())
    }

    /// Every support on the board (spec 3.3). Athens' come first; each side's in the supported pieces'
    /// tile order, the rear-right supporter before the rear-left one.
    pub fn supports<'a>(&'a self, s: &'a State) -> impl Iterator<Item = Support> + 'a {
        let occ = Occupancy::new(s);
        // Each piece has at most two supporters, one in each rear tile.
        let mut found: List<Support, { 4 * MAX_PIECES }> = List::new();
        for side in Side::BOTH {
            for &p in s.pieces(side) {
                for o in self.supporters(&occ, side, p).into_iter().flatten() {
                    let _ = found.push(Support { supporter: o.tile, supported: p.tile });
                }
            }
        }
        (0..found.len()).filter_map(move |i| found.as_slice().get(i).copied())
    }

    /// The bonuses of the piece on `tile` (spec 3.3), or `None` for an empty tile.
    pub fn bonus(&self, s: &State, tile: Tile) -> Option<Bonus> {
        let occ = Occupancy::new(s);
        let (side, p) = occ.piece_at(tile)?;
        Some(Bonus {
            breadth: self.partnered_flanks(&occ, side, p) * self.params().breadth,
            attack: self.attack_bonus(&occ, side, p),
        })
    }

    /// The attack the piece adds to each strike (spec 3.3), in half-points: its depth, and the centre's
    /// bonus while it stands on the centre.
    pub(crate) fn attack_bonus(&self, occ: &Occupancy<'_>, side: Side, p: Piece) -> u8 {
        let params = self.params();
        let centre = if p.tile == self.board().centre() { params.centre } else { 0 };
        self.supporter_count(occ, side, p) * params.depth + centre
    }

    /// How many of the piece's flanks hold a wall partner (spec 3.3): 0, 1 or 2.
    pub(crate) fn partnered_flanks(&self, occ: &Occupancy<'_>, side: Side, p: Piece) -> u8 {
        let partnered = |flank: [Slot; 2]| {
            flank.into_iter().any(|slot| self.wall_partner(occ, side, p, slot).is_some())
        };
        u8::from(partnered([Slot::Right, Slot::FrontRight]))
            + u8::from(partnered([Slot::Left, Slot::FrontLeft]))
    }

    /// How many friends support the piece (spec 3.3): its supporters, and the distinct friends that
    /// support those, one rank further back. At most 6 under rules v2's rule; at most 5 under v3's, whose
    /// two supporters face as the piece does and so share the tile directly behind it, two back.
    pub(crate) fn supporter_count(&self, occ: &Occupancy<'_>, side: Side, p: Piece) -> u8 {
        let first = self.supporters(occ, side, p);
        let [right, left] = first.map(|o| {
            o.map_or([None; 2], |o| self.supporters(occ, side, o).map(|q| q.map(|q| q.tile)))
        });
        // Only the tile directly behind the piece, two back, can support both first-rank supporters.
        let shared = left.iter().filter(|&t| t.is_some() && right.contains(t)).count();
        let behind = right.iter().flatten().count() + left.iter().flatten().count() - shared;
        u8::try_from(first.iter().flatten().count() + behind).unwrap_or(u8::MAX)
    }

    /// The friend in the piece's `slot`, if the two form a wall.
    fn wall_partner(&self, occ: &Occupancy<'_>, side: Side, p: Piece, slot: Slot) -> Option<Tile> {
        let dir = p.facing.dir_of(slot);
        let tile = self.board().neighbour(p.tile, dir)?;
        let (their_side, o) = occ.piece_at(tile)?;
        (their_side == side && wall(slot, o.facing.slot_of(dir.opposite()))).then_some(tile)
    }

    /// The piece's supporters, rear-right then rear-left: friends in its rear tiles that support it by
    /// the ruleset's rule. Under rules v2's, a friend that has it in a front tile; under v3's, a friend that
    /// faces the same way, which always has it in a front tile (design-v3-diogenes-v0.2 M1).
    fn supporters(&self, occ: &Occupancy<'_>, side: Side, p: Piece) -> [Option<Piece>; 2] {
        let rule = self.params().support;
        [Slot::RearRight, Slot::RearLeft].map(|slot| {
            let dir = p.facing.dir_of(slot);
            let (their_side, o) = occ.piece_at(self.board().neighbour(p.tile, dir)?)?;
            let supports = match rule {
                SupportRule::Front => o.facing.slot_of(dir.opposite()).group() == Group::Front,
                SupportRule::Same => o.facing == p.facing,
            };
            (their_side == side && supports).then_some(o)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::{Dir, Facing};
    use crate::ruleset::{Params, SupportRule};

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

    /// The default rules with `support`'s rule: `Front` is rules v2's, `Same` is rules v3's.
    fn rules_with(support: SupportRule) -> Ruleset {
        Ruleset::new(Params { pieces_per_side: 11, support, ..Params::default() }).unwrap()
    }

    fn walls_of(ppn: &str) -> Vec<String> {
        let rules = rules();
        let s: State = rules.parse(ppn).expect("position");
        let b = rules.board();
        rules.walls(&s).map(|w| format!("{}-{}", b.name(w.left), b.name(w.right))).collect()
    }

    fn supports_of(ppn: &str) -> Vec<String> {
        supports_in(&rules(), ppn)
    }

    fn supports_in(rules: &Ruleset, ppn: &str) -> Vec<String> {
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
            supports_in(&rules_with(SupportRule::Front), "A M 1 0-0 AHd4N4 AHe4NW4 AHe5N4 SHe6S4"),
            ["e4>e5", "d4>e5"],
            "turned in, under v2"
        );
        assert_eq!(supports_of("A M 1 0-0 AHd4N4 AHe4NE4 AHe5N4 SHe6S4"), ["d4>e5"], "turned away");
        assert!(supports_of("A M 1 0-0 AHe5N4 SHe4N4").is_empty(), "an enemy never supports");
        assert!(
            supports_of("A M 1 0-0 AHe5N4 AHe6S4 SHe9S4").is_empty(),
            "a friend in front does not"
        );
    }

    /// Rules v3 (design-v3-diogenes-v0.2 V1): a friend behind supports only if it faces the same way. e5
    /// faces N, with e4 behind it on the right and d4 on the left.
    #[test]
    fn under_v3_only_a_friend_facing_the_same_way_supports() {
        let [v2, v3] = [SupportRule::Front, SupportRule::Same].map(rules_with);
        let both = |ppn: &str| (supports_in(&v2, ppn), supports_in(&v3, ppn));
        assert_eq!(
            both("A M 1 0-0 AHd4N4 AHe4N4 AHe5N4 SHe6S4"),
            (vec!["e4>e5".into(), "d4>e5".into()], vec!["e4>e5".into(), "d4>e5".into()]),
            "facing alike, under both"
        );
        assert_eq!(
            both("A M 1 0-0 AHd4N4 AHe4NW4 AHe5N4 SHe6S4"),
            (vec!["e4>e5".into(), "d4>e5".into()], vec!["d4>e5".into()]),
            "e4 turned in: v2's supporter, not v3's"
        );
        assert_eq!(
            both("A M 1 0-0 AHd4NE4 AHe4N4 AHe5N4 SHe6S4"),
            (vec!["e4>e5".into(), "d4>e5".into()], vec!["e4>e5".into()]),
            "d4 turned in: v2's supporter, not v3's"
        );
        assert_eq!(
            both("A M 1 0-0 AHd4N4 AHe4NE4 AHe5N4 SHe6S4"),
            (vec!["d4>e5".into()], vec!["d4>e5".into()]),
            "e4 turned away: neither's"
        );
        let start = v3.show(&v3.initial()).to_string();
        assert_eq!(
            supports_in(&v3, &start),
            supports_in(&v2, &start),
            "at the start all face one way"
        );
    }

    /// Each piece with a partnered flank or a supporter, as `tile:flanks/supporters`.
    fn bonuses_of(ppn: &str) -> Vec<String> {
        bonuses_in(&rules(), ppn)
    }

    fn bonuses_in(rules: &Ruleset, ppn: &str) -> Vec<String> {
        let s: State = rules.parse(ppn).expect("position");
        let b = rules.board();
        let mut out = Vec::new();
        let occ = Occupancy::new(&s);
        for side in Side::BOTH {
            for &p in s.pieces(side) {
                let flanks = rules.partnered_flanks(&occ, side, p);
                let supporters = rules.supporter_count(&occ, side, p);
                if flanks + supporters > 0 {
                    out.push(format!("{}:{flanks}/{supporters}", b.name(p.tile)));
                }
            }
        }
        out
    }

    #[test]
    fn a_flank_counts_once() {
        // e5 has both e4 and f5 on its right flank, and e4 has a partner on each flank.
        assert_eq!(
            bonuses_of("A M 1 0-0 AHe4N4 AHe5NE4 AHf5NW4 SHe9S4"),
            ["e4:2/0", "e5:1/0", "f5:1/0"]
        );
        assert!(bonuses_of("A M 1 0-0 AHe5N4 AHf5NE4 SHe9S4").is_empty(), "turned away");
    }

    #[test]
    fn bonuses_at_the_start() {
        let rules = rules();
        let start = rules.show(&rules.initial()).to_string();
        assert_eq!(
            bonuses_of(&start),
            [
                "a1:1/0", "b1:2/0", "c1:2/0", "d1:2/0", "e1:1/0", "a2:1/1", "b2:2/2", "c2:2/2",
                "d2:2/2", "e2:2/2", "f2:1/1", "d8:1/1", "e8:2/2", "f8:2/2", "g8:2/2", "h8:2/2",
                "i8:1/1", "e9:1/0", "f9:2/0", "g9:2/0", "h9:2/0", "i9:1/0"
            ]
        );
    }

    #[test]
    fn supporters_count_two_ranks() {
        // d5 has c4 and d4 behind it, and those share c3 behind them: 2 + 3.
        assert_eq!(
            bonuses_of("A M 1 0-0 AHb3N4 AHc3N4 AHd3N4 AHc4N4 AHd4N4 AHd5N4 SHe9S4"),
            ["b3:1/0", "c3:2/0", "d3:1/0", "c4:1/2", "d4:1/2", "d5:0/5"]
        );
        // Under v2, with both supporters turned in, nothing behind them is shared: 2 + 4, the most there
        // can be.
        let v2 = rules_with(SupportRule::Front);
        assert_eq!(
            bonuses_in(
                &v2,
                "A M 1 0-0 AHc3N4 AHe3N4 AHc4NE4 AHd4NE4 AHe4NW4 AHf4NW4 AHe5N4 SHe9S4"
            ),
            ["c3:1/0", "e3:1/0", "c4:1/0", "d4:1/2", "e4:1/2", "f4:1/0", "e5:0/6"]
        );
        // Under v2, a supporter turned in still supports; turned away, it does not.
        assert_eq!(
            bonuses_in(&v2, "A M 1 0-0 AHd4N4 AHe4NW4 AHe5N4 SHe6S4"),
            ["d4:1/0", "e4:1/0", "e5:0/2"]
        );
        assert_eq!(bonuses_of("A M 1 0-0 AHd4N4 AHe4NE4 AHe5N4 SHe6S4"), ["e5:0/1"]);
        // A column: h5 has g4 and h4 behind it, then f3 and g3, which both of those share.
        assert_eq!(
            bonuses_of("A M 1 0-0 AHf3N4 AHg3N4 AHg4N4 AHh4N4 AHh5N4 SHe9S4"),
            ["f3:1/0", "g3:1/0", "g4:1/2", "h4:1/1", "h5:0/4"]
        );
    }

    /// Under v3 (design-v3-diogenes-v0.2 V1) a whole file faces one way. The two supporters, facing as the
    /// piece does, share the tile directly behind it, two back: so 2 + 3 is the most, where v2 allows 2 + 4.
    #[test]
    fn under_v3_the_ranks_face_one_way() {
        let v3 = rules_with(SupportRule::Same);
        // All facing N: as under v2, d5 has c4 and d4, then b3, c3 and d3 behind those, sharing c3.
        assert_eq!(
            bonuses_in(&v3, "A M 1 0-0 AHb3N4 AHc3N4 AHd3N4 AHc4N4 AHd4N4 AHd5N4 SHe9S4"),
            ["b3:1/0", "c3:2/0", "d3:1/0", "c4:1/2", "d4:1/2", "d5:0/5"]
        );
        // v2's most, turned in: e5 now has no supporter. d4 (NE) keeps c4 (NE) behind it, and e4 (NW) keeps
        // f4 (NW); c3 and e3, facing N, support nobody.
        assert_eq!(
            bonuses_in(
                &v3,
                "A M 1 0-0 AHc3N4 AHe3N4 AHc4NE4 AHd4NE4 AHe4NW4 AHf4NW4 AHe5N4 SHe9S4"
            ),
            ["c3:1/0", "e3:1/0", "c4:1/0", "d4:1/1", "e4:1/1", "f4:1/0"]
        );
        // e4 turned in no longer supports e5.
        assert_eq!(
            bonuses_in(&v3, "A M 1 0-0 AHd4N4 AHe4NW4 AHe5N4 SHe6S4"),
            ["d4:1/0", "e4:1/0", "e5:0/1"]
        );
    }

    /// The demo's rule also excludes the piece itself and its other supporter from the rank behind, but
    /// neither can happen: both stand in a supporter's front or on its side, never in its rear.
    #[test]
    fn a_supporters_supporter_is_never_the_piece_or_its_other_supporter() {
        // Under v2 both rear friends support in 2 × 2 of their facings, and under v3 in 1 × 1: the same.
        for (support, pairs) in [(SupportRule::Front, 24), (SupportRule::Same, 6)] {
            a_supporters_supporter_under(&rules_with(support), pairs);
        }
    }

    fn a_supporters_supporter_under(rules: &Ruleset, pairs: usize) {
        use crate::list::List;
        use crate::state::{Kind, Phase};
        let b = rules.board();
        let t = |n: &str| b.parse_tile(n).unwrap();
        let piece = |tile, f| Piece {
            tile,
            facing: Facing::new(f),
            health: 4,
            kind: Kind::Hoplite,
            stepped: true,
        };
        let mut both = 0;
        for (fp, f1, f2) in
            (0..6).flat_map(|a| (0..6).flat_map(move |b| (0..6).map(move |c| (a, b, c))))
        {
            let p = piece(t("e5"), fp);
            let [t1, t2] = [Slot::RearRight, Slot::RearLeft]
                .map(|slot| b.neighbour(p.tile, p.facing.dir_of(slot)).unwrap());
            let mut armies = [List::new(), List::new()];
            for q in [p, piece(t1, f1), piece(t2, f2)] {
                assert!(armies[0].push(q));
            }
            armies[0].as_mut_slice().sort_unstable_by_key(|q| q.tile);
            assert!(armies[1].push(piece(t("e9"), 3)));
            let s = State { armies, points: [0, 0], turn: 1, phase: Phase::Move };
            let occ = Occupancy::new(&s);
            let first = rules.supporters(&occ, Side::Athens, p);
            both += usize::from(first.iter().all(Option::is_some));
            for o in first.into_iter().flatten() {
                let other = if o.tile == t1 { t2 } else { t1 };
                for q in rules.supporters(&occ, Side::Athens, o).into_iter().flatten() {
                    assert!(q.tile != p.tile && q.tile != other, "facings {fp} {f1} {f2}");
                }
            }
        }
        assert_eq!(both, pairs, "the facings in which both support, over the piece's 6");
    }

    #[test]
    fn bonuses_scale_with_the_ruleset() {
        let rules = Ruleset::new(Params {
            pieces_per_side: 11,
            breadth: 3,
            depth: 4,
            support: SupportRule::Front,
            ..Params::default()
        })
        .unwrap();
        let s: State = rules
            .parse("A M 1 0-0 AHc3N4 AHe3N4 AHc4NE4 AHd4NE4 AHe4NW4 AHf4NW4 AHe5N4 SHe9S4")
            .unwrap();
        let b = rules.board();
        let t = |n: &str| b.parse_tile(n).unwrap();
        // e5 has the 6 supporters at 4 half-points each, and the centre's 2; e4 one partnered flank
        // at 3, and 2 supporters.
        assert_eq!(rules.bonus(&s, t("e5")), Some(Bonus { breadth: 0, attack: 26 }));
        assert_eq!(rules.bonus(&s, t("e4")), Some(Bonus { breadth: 3, attack: 8 }));
        assert_eq!(rules.bonus(&s, t("a1")), None, "an empty tile");
    }

    #[test]
    fn the_centre_adds_attack() {
        let bonus = |rules: &Ruleset, ppn: &str, tile: &str| {
            let s: State = rules.parse(ppn).expect("position");
            rules.bonus(&s, rules.board().parse_tile(tile).unwrap())
        };
        let rules = rules();
        let lone = |attack| Some(Bonus { breadth: 0, attack });
        // On the centre, a hoplite of either side strikes with 1 more: 2 half-points.
        assert_eq!(bonus(&rules, "A M 1 0-0 AHe5N4 SHe9S4", "e5"), lone(2));
        assert_eq!(bonus(&rules, "A M 1 0-0 AHa1N4 SHe5S4", "e5"), lone(2));
        assert_eq!(bonus(&rules, "A M 1 0-0 AHe4N4 SHe9S4", "e4"), lone(0), "next to it, nothing");
        // It adds to depth: d4 and e4 support e5, ½ each.
        assert_eq!(bonus(&rules, "A M 1 0-0 AHd4N4 AHe4N4 AHe5N4 SHe9S4", "e5"), lone(4));
        let off = Ruleset::new(Params { centre: 0, ..Params::default() }).unwrap();
        assert_eq!(bonus(&off, "A M 1 0-0 AHd4N4 AHe4N4 AHe5N4 SHe9S4", "e5"), lone(2));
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
        fn walls_supports_and_bonuses_commute_with_every_symmetry(s in arb_state()) {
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
                for p in s.pieces(Side::Athens).iter().chain(s.pieces(Side::Sparta)) {
                    prop_assert_eq!(rules.bonus(&image, p.tile.map(g, board)), rules.bonus(&s, p.tile));
                }
            }
        }
    }
}
