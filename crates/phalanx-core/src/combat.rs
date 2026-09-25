//! Combat (spec 3.3, 3.7): who strikes whom, where each strike lands, and how hard.

use crate::board::{Board, Tile};
use crate::hex::{Group, Slot};
use crate::list::List;
use crate::ruleset::Ruleset;
use crate::state::{MAX_PIECES, Piece, Side, State};
use crate::symmetry::{Sym, Symmetric};

/// The damage of one strike (spec 3.3): attack plus any wall bonus, minus the armor that counts for
/// the group struck. Only the front can stop a strike completely; sides and rear always take 1.
pub(crate) fn damage(attack: u8, wall: u8, armor: u8, group: Group) -> u8 {
    let (armor, floor) = match group {
        Group::Front => (i16::from(armor) + 1, 0),
        Group::Side => (i16::from(armor), 1),
        Group::Rear => (i16::from(armor.saturating_sub(1)), 1),
    };
    let raw = i16::from(attack) + i16::from(wall) - armor;
    u8::try_from(raw.max(floor)).unwrap_or(u8::MAX)
}

/// A striker's targets: the one enemy in its front tiles, or both (front-left, then front-right).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Options {
    /// A single enemy in front: no choice.
    One(Tile),
    /// Enemies in both front tiles: the owner chooses.
    Two {
        /// The enemy in the front-left tile.
        left: Tile,
        /// The enemy in the front-right tile.
        right: Tile,
    },
}

impl Default for Options {
    fn default() -> Options {
        Options::One(Tile::default())
    }
}

/// A piece that strikes in the combat, and its options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Striker {
    /// Its side.
    pub side: Side,
    /// Where it stands.
    pub tile: Tile,
    /// Whom it may strike.
    pub options: Options,
}

/// Every striker of a combat, in tile order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Strikers(List<Striker, { 2 * MAX_PIECES }>);

impl Strikers {
    /// All strikers, in tile order.
    pub fn as_slice(&self) -> &[Striker] {
        self.0.as_slice()
    }

    /// A side's strikers that have two options, in tile order.
    pub fn choosers(&self, side: Side) -> impl Iterator<Item = &Striker> {
        self.as_slice()
            .iter()
            .filter(move |s| s.side == side && matches!(s.options, Options::Two { .. }))
    }
}

/// One strike: who hits whom, where it lands, and the damage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Strike {
    /// The striker's tile.
    pub attacker: Tile,
    /// The target's tile.
    pub defender: Tile,
    /// Where it lands on the target.
    pub group: Group,
    /// The damage it does.
    pub damage: u8,
}

/// A pair of side-by-side friends facing the same way, left member first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WallLink {
    /// The member whose right-side tile holds the other.
    pub left: Tile,
    /// The member on its right.
    pub right: Tile,
}

impl Symmetric for Options {
    fn map(&self, g: Sym, board: &Board) -> Options {
        match *self {
            Options::One(t) => Options::One(t.map(g, board)),
            Options::Two { left, right } => {
                let [left, right] = [left, right].map(|t| t.map(g, board));
                // The mirror swaps front-left and front-right.
                if g.mirror() {
                    Options::Two { left: right, right: left }
                } else {
                    Options::Two { left, right }
                }
            }
        }
    }
}

impl Symmetric for Striker {
    fn map(&self, g: Sym, board: &Board) -> Striker {
        Striker {
            side: self.side,
            tile: self.tile.map(g, board),
            options: self.options.map(g, board),
        }
    }
}

impl Symmetric for Strikers {
    fn map(&self, g: Sym, board: &Board) -> Strikers {
        let mut out = self.0;
        for st in out.as_mut_slice() {
            *st = st.map(g, board);
        }
        out.as_mut_slice().sort_unstable_by_key(|st: &Striker| st.tile);
        Strikers(out)
    }
}

impl Symmetric for Strike {
    fn map(&self, g: Sym, board: &Board) -> Strike {
        // Where a strike lands and how hard depend only on how the two pieces stand to each other.
        Strike {
            attacker: self.attacker.map(g, board),
            defender: self.defender.map(g, board),
            ..*self
        }
    }
}

impl Symmetric for WallLink {
    fn map(&self, g: Sym, board: &Board) -> WallLink {
        let [left, right] = [self.left, self.right].map(|t| t.map(g, board));
        // The mirror swaps left and right, so the other member now leads.
        if g.mirror() { WallLink { left: right, right: left } } else { WallLink { left, right } }
    }
}

impl Ruleset {
    /// Every piece with an enemy in a front tile, and its options (spec 3.7), in tile order. In phase C
    /// this is the pending combat; it is a plain query on the board in any phase.
    pub fn strikers(&self, s: &State) -> Strikers {
        let board = self.board();
        let mut out = List::new();
        for side in Side::BOTH {
            for p in s.pieces(side) {
                let enemy =
                    |d| board.neighbour(p.tile, d).filter(|&t| owner(s, t) == Some(side.other()));
                let [left, right] = p.facing.front_dirs().map(enemy);
                let options = match (left, right) {
                    (Some(left), Some(right)) => Options::Two { left, right },
                    (Some(t), None) | (None, Some(t)) => Options::One(t),
                    (None, None) => continue,
                };
                let _ = out.push(Striker { side, tile: p.tile, options });
            }
        }
        out.as_mut_slice().sort_unstable_by_key(|st: &Striker| st.tile);
        Strikers(out)
    }

    /// The strike from the piece on `attacker` at the piece on `defender`, judged on `s`'s board:
    /// where it lands on the defender, and its damage with any wall bonus. `None` unless they are
    /// enemies and the defender stands in one of the attacker's front tiles.
    pub fn strike(&self, s: &State, attacker: Tile, defender: Tile) -> Option<Strike> {
        let board = self.board();
        let (side, a) = s.piece_at(attacker)?;
        let (other, d) = s.piece_at(defender)?;
        if other == side {
            return None;
        }
        let dir = a
            .facing
            .front_dirs()
            .into_iter()
            .find(|&k| board.neighbour(attacker, k) == Some(defender))?;
        let group = d.facing.slot_of(dir.opposite()).group();
        let stats = self.params().hoplite;
        let wall = if self.in_wall(s, side, a) { self.params().wall_bonus } else { 0 };
        Some(Strike {
            attacker,
            defender,
            group,
            damage: damage(stats.attack, wall, stats.armor, group),
        })
    }

    /// The wall links on the board, for display: each pair of side-by-side friends with the same
    /// facing, once, left member first. Athens' links come first, each side's in tile order.
    pub fn walls<'a>(&'a self, s: &'a State) -> impl Iterator<Item = WallLink> + 'a {
        Side::BOTH.into_iter().flat_map(move |side| {
            s.pieces(side).iter().filter_map(move |&p| {
                self.partner(s, side, p, Slot::Right).map(|right| WallLink { left: p.tile, right })
            })
        })
    }

    /// Whether the piece stands in a wall: a friend on a side tile with the same facing.
    fn in_wall(&self, s: &State, side: Side, p: Piece) -> bool {
        [Slot::Left, Slot::Right].into_iter().any(|slot| self.partner(s, side, p, slot).is_some())
    }

    /// The tile on the piece's `slot` side, if a friend facing the same way stands there.
    fn partner(&self, s: &State, side: Side, p: Piece, slot: Slot) -> Option<Tile> {
        let tile = self.board().neighbour(p.tile, p.facing.dir_of(slot))?;
        let (other_side, other) = s.piece_at(tile)?;
        (other_side == side && other.facing == p.facing).then_some(tile)
    }
}

fn owner(s: &State, t: Tile) -> Option<Side> {
    s.piece_at(t).map(|(side, _)| side)
}

#[cfg(test)]
mod strike_tests {
    use super::*;

    fn rules() -> Ruleset {
        Ruleset::default()
    }

    /// The strikes on Athens' hoplite at e5 (facing N) from the given Spartan pieces.
    fn on_e5(sparta: &str) -> Vec<(String, Group, u8)> {
        let rules = rules();
        let s: State = rules.parse(&format!("S C 8 0-0 AHe5N4 {sparta}")).expect("position");
        let b = rules.board();
        let e5 = b.parse_tile("e5").unwrap();
        s.pieces(Side::Sparta)
            .iter()
            .filter_map(|p| rules.strike(&s, p.tile, e5))
            .map(|st| (b.name(st.attacker).to_string(), st.group, st.damage))
            .collect()
    }

    #[test]
    fn where_strikes_land_and_what_they_do() {
        use Group::{Front, Rear, Side as S};
        assert_eq!(on_e5("SHf5NW4"), [("f5".into(), S, 1)]);
        assert_eq!(on_e5("SHe4N4"), [("e4".into(), Rear, 2)]);
        assert_eq!(on_e5("SHd4NE4"), [("d4".into(), Rear, 2)]);
        assert_eq!(on_e5("SHd5SE4"), [("d5".into(), S, 1)]);
        assert_eq!(on_e5("SHe6S4"), [("e6".into(), Front, 0)]);
        assert_eq!(on_e5("SHf6SW4"), [("f6".into(), Front, 0)]);
        assert_eq!(on_e5("SHe4N4 SHf4N4"), [("e4".into(), Rear, 3)], "a wall adds 1");
        assert_eq!(on_e5("SHf5NW4 SHg6NW4"), [("f5".into(), S, 2)]);
        assert_eq!(on_e5("SHe6S4 SHf6S4"), [("e6".into(), Front, 1), ("f6".into(), Front, 1)]);
        assert_eq!(
            on_e5("SHd4N4 SHe4N4 SHf4N4"),
            [("d4".into(), Rear, 3), ("e4".into(), Rear, 3)],
            "the wall bonus counts once"
        );
    }

    #[test]
    fn no_bonus_without_a_true_wall() {
        use Group::Rear;
        // A different facing, a partner on a front tile, or a same-facing enemy is not a wall.
        assert_eq!(on_e5("SHe4N4 SHf4NE4"), [("e4".into(), Rear, 2)]);
        assert_eq!(on_e5("SHe4N4 SHf5N4"), [("e4".into(), Rear, 2)]);
        let rules = rules();
        let s: State = rules.parse("S C 8 0-0 AHf4N4 AHe5N4 SHe4N4").unwrap();
        let b = rules.board();
        let st = rules.strike(&s, b.parse_tile("e4").unwrap(), b.parse_tile("e5").unwrap());
        assert_eq!(st.map(|x| (x.group, x.damage)), Some((Rear, 2)));
    }

    /// The worked example (spec 3.9) after `g5-g6:NW`, with its combat pending.
    const AFTER: &str = "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    fn strikers_of(ppn: &str) -> Vec<String> {
        let rules = rules();
        let s: State = rules.parse(ppn).expect("position");
        show_strikers(&rules, &rules.strikers(&s))
    }

    /// Each striker as `<side> <tile>><target>` or `<side> <tile>><left>|<right>`.
    fn show_strikers(rules: &Ruleset, strikers: &Strikers) -> Vec<String> {
        let b = rules.board();
        strikers
            .as_slice()
            .iter()
            .map(|st| match st.options {
                Options::One(t) => {
                    format!("{} {}>{}", st.side.letter(), b.name(st.tile), b.name(t))
                }
                Options::Two { left, right } => {
                    format!(
                        "{} {}>{}|{}",
                        st.side.letter(),
                        b.name(st.tile),
                        b.name(left),
                        b.name(right)
                    )
                }
            })
            .collect()
    }

    #[test]
    fn strikers_of_the_worked_example() {
        assert_eq!(
            strikers_of(AFTER),
            ["A d4>e5", "A e4>e5", "S e5>e4|d4", "A g6>f6|g7", "S g7>g6"]
        );
        let rules = rules();
        let s: State = rules.parse(AFTER).unwrap();
        let b = rules.board();
        let t = |n: &str| b.parse_tile(n).unwrap();
        let st = |a, d| rules.strike(&s, t(a), t(d)).map(|x| (x.group, x.damage));
        assert_eq!(st("g6", "f6"), Some((Group::Side, 1)));
        assert_eq!(st("g6", "g7"), Some((Group::Front, 0)));
        assert_eq!(st("g7", "g6"), Some((Group::Front, 0)));
        assert_eq!(st("d4", "e5"), Some((Group::Front, 1)));
        assert_eq!(st("e5", "d4"), Some((Group::Front, 0)));
        assert_eq!(st("d4", "e4"), None, "friends never strike each other");
        let sw = "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6SW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";
        let s: State = rules.parse(sw).unwrap();
        assert_eq!(
            rules.strike(&s, t("g7"), t("g6")).map(|x| (x.group, x.damage)),
            Some((Group::Side, 1))
        );
        let trap = "A C 23 1-2 AHb3N4 AHf3N4 AHd4N3 AHe4N4 AHc5N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";
        let s: State = rules.parse(trap).unwrap();
        let hits: Vec<(Group, u8)> = ["c6", "d6"]
            .iter()
            .filter_map(|a| rules.strike(&s, t(a), t("c5")))
            .map(|x| (x.group, x.damage))
            .collect();
        assert_eq!(hits, [(Group::Front, 1), (Group::Front, 1)]);
        assert!(strikers_of(trap).contains(&"A c5>c6|d6".to_string()));
    }

    #[test]
    fn walls_of_the_start() {
        let rules = rules();
        let s = rules.initial();
        let b = rules.board();
        let links: Vec<String> =
            rules.walls(&s).map(|w| format!("{}-{}", b.name(w.left), b.name(w.right))).collect();
        assert_eq!(
            links,
            [
                "a2-b2", "b2-c2", "c2-d2", "d2-e2", "e2-f2", "e8-d8", "f8-e8", "g8-f8", "h8-g8",
                "i8-h8"
            ]
        );
    }

    #[test]
    fn symmetries_move_the_tiles_and_the_mirror_swaps_left_and_right() {
        let rules = rules();
        let b = rules.board();
        let t = |n: &str| b.parse_tile(n).unwrap();
        let r1 = Sym::new(1, false);
        // g6 facing NW has f6 front-left and g7 front-right. A sixth of a turn takes it to f4 facing
        // N, with f5 and g5 in front; the mirror takes it to d6 facing NE, where g7's image e7 is
        // front-left.
        let two = Options::Two { left: t("f6"), right: t("g7") };
        assert_eq!(two.map(r1, b), Options::Two { left: t("f5"), right: t("g5") });
        assert_eq!(two.map(Sym::MIRROR, b), Options::Two { left: t("e7"), right: t("e6") });
        assert_eq!(Options::One(t("f6")).map(Sym::MIRROR, b), Options::One(t("e6")));
        let striker = Striker { side: Side::Athens, tile: t("g6"), options: two };
        assert_eq!(
            striker.map(Sym::MIRROR, b),
            Striker { side: Side::Athens, tile: t("d6"), options: two.map(Sym::MIRROR, b) }
        );
        let strike = Strike { attacker: t("g6"), defender: t("f6"), group: Group::Side, damage: 1 };
        assert_eq!(
            strike.map(Sym::MIRROR, b),
            Strike { attacker: t("d6"), defender: t("e6"), ..strike }
        );
        // Athens' a2-b2 link at the start: a sixth of a turn gives b6-b5 facing NE; the mirror sends a2
        // to f2 and b2 to e2, and e2 is now the left member.
        let link = WallLink { left: t("a2"), right: t("b2") };
        assert_eq!(link.map(r1, b), WallLink { left: t("b6"), right: t("b5") });
        assert_eq!(link.map(Sym::MIRROR, b), WallLink { left: t("e2"), right: t("f2") });
    }

    #[test]
    fn mapped_strikers_stay_in_tile_order() {
        let rules = rules();
        let s: State = rules.parse(AFTER).unwrap();
        assert_eq!(
            show_strikers(&rules, &rules.strikers(&s).map(Sym::ROT180, rules.board())),
            ["S c3>c4", "A c4>d4|c3", "S e5>e6|f6", "A e6>e5", "A f6>e5"]
        );
    }
}

#[cfg(test)]
mod damage_tests {
    use super::*;
    use crate::hex::Group::{Front, Rear, Side};

    #[test]
    fn the_v1_table() {
        let table: Vec<[u8; 2]> =
            [Front, Side, Rear].iter().map(|&g| [damage(3, 0, 2, g), damage(3, 1, 2, g)]).collect();
        assert_eq!(table, [[0, 1], [1, 2], [2, 3]]);
    }

    #[test]
    fn edge_values() {
        assert_eq!(
            [damage(1, 0, 8, Front), damage(1, 0, 8, Side), damage(1, 0, 8, Rear)],
            [0, 1, 1]
        );
        assert_eq!(damage(3, 0, 0, Rear), 3, "rear armor never goes below 0");
        assert_eq!(damage(9, 3, 0, Rear), 12, "the largest strike the ruleset bounds allow");
    }

    #[test]
    fn laws_over_the_validated_ranges() {
        for attack in 1..=9 {
            for wall in 0..=3 {
                for armor in 0..=8 {
                    let [f, s, r] = [Front, Side, Rear].map(|g| damage(attack, wall, armor, g));
                    assert!(s >= 1 && r >= 1, "sides and rear always take 1");
                    assert!(
                        f <= s && s <= r,
                        "the further round, the harder: {attack} {wall} {armor}"
                    );
                    assert!(r <= 12);
                }
            }
        }
    }
}
