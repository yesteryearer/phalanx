//! Combat (spec 3.3, 3.7): who strikes whom, where each strike lands and how hard, and what each
//! defender takes.

use crate::assignment::Assignment;
use crate::board::{Board, Tile};
use crate::hex::Group;
use crate::list::List;
use crate::ruleset::{Ruleset, TallyRule};
use crate::state::{MAX_PIECES, Occupancy, Outcome, Phase, Side, State};
use crate::symmetry::{Sym, Symmetric};

/// All the strikes on one defender in a combat, tallied (spec 3.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Hit {
    /// The piece struck.
    pub defender: Tile,
    /// The strikes' attacks summed, in half-points.
    pub attack: u16,
    /// The defender's armor in the weakest direction struck, in points. Under rules v4 each direction's
    /// strikes meet that direction's own armor, so the damage is not simply the attack less this
    /// (design-v4 M5).
    pub armor: i8,
    /// The damage: attack less twice the armor, halved and rounded down, never below 0.
    pub damage: u8,
}

/// Tallies the strikes on `defender`, each a group struck and an attack in half-points (spec 3.3):
/// `armor` is the defender's own and `breadth` its front armor from walls. Under the weakest direction
/// all the strikes meet the armor of the most exposed direction struck. Per direction (rules v4), each
/// direction's strikes meet that direction's own armor, and what gets through is added up and halved
/// once (design-v4 A1, M2, M3). `None` without strikes.
fn tally(
    defender: Tile,
    strikes: impl IntoIterator<Item = (Group, u8)>,
    armor: u8,
    breadth: u8,
    rule: TallyRule,
) -> Option<Hit> {
    // Each direction's attack, and whether it was struck: front, side and rear.
    let (mut attacks, mut struck, mut weakest) = ([0u16; 3], [false; 3], None);
    for (group, halves) in strikes {
        // Front armor is at least one more than a side's, which is one more than the rear's, so the
        // weakest direction struck is the most exposed: Group orders Front < Side < Rear.
        weakest = weakest.max(Some(group));
        attacks[group as usize] += u16::from(halves);
        struck[group as usize] = true;
    }
    let weakest = weakest?;
    let own = i8::try_from(armor).unwrap_or(i8::MAX);
    let armor_of = |group| {
        own + match group {
            Group::Front => 1 + i8::try_from(breadth).unwrap_or(i8::MAX),
            Group::Side => 0,
            Group::Rear => -1,
        }
    };
    let through = |attack: u16, armor: i8| (i32::from(attack) - 2 * i32::from(armor)).max(0);
    let attack = attacks.iter().sum();
    let halves = match rule {
        TallyRule::Weakest => through(attack, armor_of(weakest)),
        TallyRule::Direction => [Group::Front, Group::Side, Group::Rear]
            .into_iter()
            .filter(|&group| struck[group as usize])
            .map(|group| through(attacks[group as usize], armor_of(group)))
            .sum(),
    };
    let damage = u8::try_from(halves / 2).unwrap_or(u8::MAX);
    Some(Hit { defender, attack, armor: armor_of(weakest), damage })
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

/// One strike: who hits whom, where it lands, and how hard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Strike {
    /// The striker's tile.
    pub attacker: Tile,
    /// The target's tile.
    pub defender: Tile,
    /// Where it lands on the target.
    pub group: Group,
    /// The striker's attack, in half-points: its attack plus its depth, and the centre's bonus if it
    /// stands there (spec 3.3).
    pub attack: u8,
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
        // Where a strike lands and how hard depend only on how the pieces stand to each other and to
        // the centre, which every symmetry keeps in place.
        Strike {
            attacker: self.attacker.map(g, board),
            defender: self.defender.map(g, board),
            ..*self
        }
    }
}

impl Symmetric for Hit {
    fn map(&self, g: Sym, board: &Board) -> Hit {
        Hit { defender: self.defender.map(g, board), ..*self }
    }
}

impl Ruleset {
    /// Every piece with an enemy in a front tile, and its options (spec 3.7), in tile order. In phase C
    /// this is the pending combat; it is a plain query on the board in any phase.
    pub fn strikers(&self, s: &State) -> Strikers {
        self.strikers_in(&Occupancy::new(s))
    }

    /// The strikers of the board whose occupancy is `occ`: [`Ruleset::strikers`] without building it
    /// again.
    pub(crate) fn strikers_in(&self, occ: &Occupancy<'_>) -> Strikers {
        let board = self.board();
        let mut out = List::new();
        for side in Side::BOTH {
            for p in occ.state().pieces(side) {
                let enemy =
                    |d| board.neighbour(p.tile, d).filter(|&t| occ.owner(t) == Some(side.other()));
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
    /// where it lands on the defender, and the attacker's attack with its depth and, on the centre,
    /// the centre's bonus. `None` unless they are enemies and the defender stands in one of the
    /// attacker's front tiles.
    pub fn strike(&self, s: &State, attacker: Tile, defender: Tile) -> Option<Strike> {
        self.strike_in(&Occupancy::new(s), attacker, defender)
    }

    /// The strike from `attacker` at `defender` on the board whose occupancy is `occ`.
    pub(crate) fn strike_in(
        &self,
        occ: &Occupancy<'_>,
        attacker: Tile,
        defender: Tile,
    ) -> Option<Strike> {
        let board = self.board();
        let (side, a) = occ.piece_at(attacker)?;
        let (other, d) = occ.piece_at(defender)?;
        if other == side {
            return None;
        }
        let dir = a
            .facing
            .front_dirs()
            .into_iter()
            .find(|&k| board.neighbour(attacker, k) == Some(defender))?;
        let group = d.facing.slot_of(dir.opposite()).group();
        let attack = 2 * self.params().hoplite.attack + self.attack_bonus(occ, side, a);
        Some(Strike { attacker, defender, group, attack })
    }

    /// The hit that `strikes`, all on the piece on `defender`, make on the board whose occupancy is
    /// `occ` (spec 3.3), with the defender's armor and its breadth there. `None` without strikes or a
    /// defender.
    pub(crate) fn hit(
        &self,
        occ: &Occupancy<'_>,
        defender: Tile,
        strikes: impl IntoIterator<Item = Strike>,
    ) -> Option<Hit> {
        let (side, d) = occ.piece_at(defender)?;
        let p = self.params();
        let breadth = self.partnered_flanks(occ, side, d) * p.breadth;
        let strikes = strikes.into_iter().map(|x| (x.group, x.attack));
        tally(defender, strikes, p.hoplite.armor, breadth, p.tally)
    }
}

/// Why an assignment was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignmentError {
    /// The position has no combat pending.
    WrongPhase,
    /// A two-option striker of `side` has no pick.
    Missing {
        /// The side.
        side: Side,
        /// The striker left without a pick.
        striker: Tile,
    },
    /// A pick names a tile that is not one of `side`'s two-option strikers.
    Unexpected {
        /// The side.
        side: Side,
        /// The tile named as a striker.
        striker: Tile,
    },
    /// A pick's target is not one of the striker's two options.
    BadTarget {
        /// The side.
        side: Side,
        /// The striker.
        striker: Tile,
        /// The target named.
        target: Tile,
    },
}

/// What a combat did: every strike, every hit, the pieces removed, and what happened at the end of
/// the turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CombatReport {
    strikes: List<Strike, { 2 * MAX_PIECES }>,
    hits: List<Hit, { 2 * MAX_PIECES }>,
    removed: List<Tile, { 2 * MAX_PIECES }>,
    scored: Option<Side>,
    outcome: Option<Outcome>,
}

impl CombatReport {
    /// Every strike, in attacker tile order.
    pub fn strikes(&self) -> &[Strike] {
        self.strikes.as_slice()
    }

    /// Every struck piece's hit, in defender tile order.
    pub fn hits(&self) -> &[Hit] {
        self.hits.as_slice()
    }

    /// The tiles of the pieces removed, in tile order.
    pub fn removed(&self) -> &[Tile] {
        self.removed.as_slice()
    }

    /// The side that scored at the next turn's scoring moment, if one did.
    pub const fn scored(&self) -> Option<Side> {
        self.scored
    }

    /// How the game ended, if it did.
    pub const fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }
}

impl Symmetric for CombatReport {
    fn map(&self, g: Sym, board: &Board) -> CombatReport {
        let mut report = *self;
        for st in report.strikes.as_mut_slice() {
            *st = st.map(g, board);
        }
        report.strikes.as_mut_slice().sort_unstable_by_key(|st: &Strike| st.attacker);
        for h in report.hits.as_mut_slice() {
            *h = h.map(g, board);
        }
        report.hits.as_mut_slice().sort_unstable_by_key(|h: &Hit| h.defender);
        for t in report.removed.as_mut_slice() {
            *t = t.map(g, board);
        }
        report.removed.as_mut_slice().sort_unstable();
        report
    }
}

impl Ruleset {
    /// Resolves the pending combat (spec 3.7, 3.5 steps 3–6): each side's picks for its two-option
    /// strikers, then every strike and every defender's hit judged on the board before any damage,
    /// all damage at once, the removal of pieces left at 0, and the end of the turn.
    ///
    /// # Errors
    /// Why an assignment does not fit this combat, Athens' checked first.
    pub fn resolve_combat(
        &self,
        s: &State,
        athens: &Assignment,
        sparta: &Assignment,
    ) -> Result<(State, CombatReport), AssignmentError> {
        if s.phase() != Phase::Combat {
            return Err(AssignmentError::WrongPhase);
        }
        let occ = Occupancy::new(s);
        let attackers = self.strikers_in(&occ);
        let picks = [athens, sparta];
        for (side, assignment) in Side::BOTH.into_iter().zip(picks) {
            check(&attackers, side, assignment)?;
        }
        let mut strikes = List::new();
        for st in attackers.as_slice() {
            let target = match st.options {
                Options::One(t) => Some(t),
                Options::Two { .. } => picks[st.side.index()].target_of(st.tile),
            };
            // Judged on `s`, so every strike sees the board as it was before any damage.
            if let Some(strike) = target.and_then(|t| self.strike_in(&occ, st.tile, t)) {
                let _ = strikes.push(strike);
            }
        }
        let mut by_defender = strikes;
        by_defender.as_mut_slice().sort_unstable_by_key(|x: &Strike| x.defender);
        let mut next = *s;
        let mut hits = List::new();
        for run in by_defender.as_slice().chunk_by(|a, b| a.defender == b.defender) {
            let Some(hit) =
                run.first().and_then(|x| self.hit(&occ, x.defender, run.iter().copied()))
            else {
                continue;
            };
            let _ = hits.push(hit);
            for army in &mut next.armies {
                if let Ok(i) = army.as_slice().binary_search_by_key(&hit.defender, |p| p.tile) {
                    let piece = &mut army.as_mut_slice()[i];
                    piece.health = piece.health.saturating_sub(hit.damage);
                }
            }
        }
        let mut removed = List::new();
        for army in &mut next.armies {
            for p in army.as_slice().iter().filter(|p| p.health == 0) {
                let _ = removed.push(p.tile);
            }
            army.retain(|p| p.health > 0);
        }
        removed.as_mut_slice().sort_unstable();
        let (next, scored) = crate::turn::finish(self, next);
        Ok((next, CombatReport { strikes, hits, removed, scored, outcome: next.outcome() }))
    }
}

impl Ruleset {
    /// Whether one side's assignment fits the pending combat (spec 3.7): a pick for each of `side`'s
    /// strikers with two options and no others, each naming one of that striker's options. The session
    /// checks each side's picks when they are submitted, before the other side's are known.
    ///
    /// # Errors
    /// `WrongPhase` when no combat is pending, and otherwise why the picks do not fit.
    pub fn validate_assignment(
        &self,
        s: &State,
        side: Side,
        assignment: &Assignment,
    ) -> Result<(), AssignmentError> {
        if s.phase() != Phase::Combat {
            return Err(AssignmentError::WrongPhase);
        }
        check(&self.strikers(s), side, assignment)
    }
}

/// Whether `side`'s picks name exactly its two-option strikers, each with one of its two options.
fn check(strikers: &Strikers, side: Side, assignment: &Assignment) -> Result<(), AssignmentError> {
    use AssignmentError::{BadTarget, Missing, Unexpected};
    let mut picks = assignment.picks().iter();
    for c in strikers.choosers(side) {
        match picks.next() {
            Some(p) if p.striker < c.tile => return Err(Unexpected { side, striker: p.striker }),
            Some(p) if p.striker == c.tile => {
                if let Options::Two { left, right } = c.options
                    && p.target != left
                    && p.target != right
                {
                    return Err(BadTarget { side, striker: p.striker, target: p.target });
                }
            }
            _ => return Err(Missing { side, striker: c.tile }),
        }
    }
    picks.next().map_or(Ok(()), |p| Err(Unexpected { side, striker: p.striker }))
}

#[cfg(test)]
mod strike_tests {
    use super::*;
    use crate::ruleset::{Params, SupportRule};

    fn rules() -> Ruleset {
        Ruleset::default()
    }

    /// The strikes on Athens' hoplite at e5 (facing N) from the given Spartan pieces.
    fn on_e5(sparta: &str) -> Vec<(String, Group, u8)> {
        on_e5_in(&rules(), sparta)
    }

    fn on_e5_in(rules: &Ruleset, sparta: &str) -> Vec<(String, Group, u8)> {
        let s: State = rules.parse(&format!("S C 8 0-0 AHe5N4 {sparta}")).expect("position");
        let b = rules.board();
        let e5 = b.parse_tile("e5").unwrap();
        s.pieces(Side::Sparta)
            .iter()
            .filter_map(|p| rules.strike(&s, p.tile, e5))
            .map(|st| (b.name(st.attacker).to_string(), st.group, st.attack))
            .collect()
    }

    #[test]
    fn where_strikes_land() {
        use Group::{Front, Rear, Side as S};
        // Attack 1, in half-points.
        assert_eq!(on_e5("SHf5NW4"), [("f5".into(), S, 2)]);
        assert_eq!(on_e5("SHe4N4"), [("e4".into(), Rear, 2)]);
        assert_eq!(on_e5("SHd4NE4"), [("d4".into(), Rear, 2)]);
        assert_eq!(on_e5("SHd5SE4"), [("d5".into(), S, 2)]);
        assert_eq!(on_e5("SHe6S4"), [("e6".into(), Front, 2)]);
        assert_eq!(on_e5("SHf6SW4"), [("f6".into(), Front, 2)]);
        assert_eq!(on_e5("SHe4N4 SHf4N4"), [("e4".into(), Rear, 2)], "a wall adds no attack");
    }

    #[test]
    fn depth_adds_to_a_strike() {
        use Group::Front;
        let v2 = Ruleset::new(Params { support: SupportRule::Front, ..Params::default() }).unwrap();
        // Under v2, e6 is supported by e7 and by f7, turned in toward it, and e8 supports e7: ½ each.
        assert_eq!(on_e5_in(&v2, "SHe6S4 SHe7S4 SHf7SW4 SHe8S4"), [("e6".into(), Front, 5)]);
        // Turned away, f7 no longer supports e6.
        assert_eq!(on_e5_in(&v2, "SHe6S4 SHe7S4 SHf7SE4 SHe8S4"), [("e6".into(), Front, 4)]);
    }

    /// Under v3 (design-v3-diogenes-v0.2 V1) only a friend facing the same way supports: f7 turned in
    /// adds nothing, and f7 facing S adds its ½.
    #[test]
    fn under_v3_depth_needs_the_same_facing() {
        use Group::Front;
        let v3 = Ruleset::new(Params { support: SupportRule::Same, ..Params::default() }).unwrap();
        assert_eq!(on_e5_in(&v3, "SHe6S4 SHe7S4 SHf7SW4 SHe8S4"), [("e6".into(), Front, 4)]);
        assert_eq!(on_e5_in(&v3, "SHe6S4 SHe7S4 SHf7S4 SHe8S4"), [("e6".into(), Front, 5)]);
        assert_eq!(on_e5_in(&v3, "SHe6S4 SHe7S4 SHf7SE4 SHe8S4"), [("e6".into(), Front, 4)]);
    }

    #[test]
    fn the_centre_adds_to_a_strike() {
        // e5, on the centre, strikes e6 at 1 + 1; e6, off it, strikes back at 1. Without the centre's
        // bonus, both strike at 1.
        let [with, without] = [2, 0].map(|centre| {
            let rules = Ruleset::new(Params { centre, ..Params::default() }).unwrap();
            let s: State = rules.parse("A C 7 0-0 AHe5N4 SHe6S4").unwrap();
            let t = |n: &str| rules.board().parse_tile(n).unwrap();
            [("e5", "e6"), ("e6", "e5")]
                .map(|(a, d)| rules.strike(&s, t(a), t(d)).map(|x| x.attack))
        });
        assert_eq!(with, [Some(4), Some(2)]);
        assert_eq!(without, [Some(2), Some(2)]);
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
        let st = |a, d| rules.strike(&s, t(a), t(d)).map(|x| (x.group, x.attack));
        assert_eq!(st("g6", "f6"), Some((Group::Side, 2)));
        assert_eq!(st("g6", "g7"), Some((Group::Front, 2)));
        assert_eq!(st("g7", "g6"), Some((Group::Front, 2)));
        assert_eq!(st("d4", "e5"), Some((Group::Front, 2)));
        assert_eq!(
            st("e5", "d4"),
            Some((Group::Front, 6)),
            "e5 is on the centre, f6 supports it, and g7 supports f6"
        );
        assert_eq!(st("d4", "e4"), None, "friends never strike each other");
        let sw = "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6SW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";
        let s: State = rules.parse(sw).unwrap();
        assert_eq!(
            rules.strike(&s, t("g7"), t("g6")).map(|x| (x.group, x.attack)),
            Some((Group::Side, 2))
        );
        assert_eq!(
            rules.strike(&s, t("g6"), t("f6")).map(|x| (x.group, x.attack)),
            Some((Group::Side, 2))
        );
        let trap = "A C 23 1-2 AHb3N4 AHf3N4 AHd4N3 AHe4N4 AHc5N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";
        let s: State = rules.parse(trap).unwrap();
        let hits: Vec<(Group, u8)> = ["c6", "d6"]
            .iter()
            .filter_map(|a| rules.strike(&s, t(a), t("c5")))
            .map(|x| (x.group, x.attack))
            .collect();
        assert_eq!(hits, [(Group::Front, 2), (Group::Front, 2)]);
        let back =
            ["c6", "d6"].map(|d| rules.strike(&s, t("c5"), t(d)).map(|x| (x.group, x.attack)));
        assert_eq!(back, [Some((Group::Front, 2)); 2], "c5 has no one behind it");
        assert!(strikers_of(trap).contains(&"A c5>c6|d6".to_string()));
    }

    #[test]
    fn symmetries_move_the_tiles_and_the_mirror_swaps_front_left_and_front_right() {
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
        let strike = Strike { attacker: t("g6"), defender: t("f6"), group: Group::Side, attack: 2 };
        assert_eq!(
            strike.map(Sym::MIRROR, b),
            Strike { attacker: t("d6"), defender: t("e6"), ..strike }
        );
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
mod resolve_tests {
    use super::*;

    /// The worked example (spec 3.9) after `g5-g6:NW`, with its combat pending.
    const AFTER: &str = "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    fn assignment(rules: &Ruleset, text: &str) -> Assignment {
        if text.is_empty() {
            return Assignment::new();
        }
        let (_, a) =
            rules.parse::<(Side, Assignment)>(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        a
    }

    /// Resolves and reports: the next position, the strikes as `att>def:<F|S|R><attack>`, the hits as
    /// `def:<damage>`, and the removed tiles.
    fn resolve(
        ppn: &str,
        athens: &str,
        sparta: &str,
    ) -> Result<(String, String, String, String), AssignmentError> {
        resolve_in(&Ruleset::default(), ppn, athens, sparta)
    }

    /// The same under `rules`.
    fn resolve_in(
        rules: &Ruleset,
        ppn: &str,
        athens: &str,
        sparta: &str,
    ) -> Result<(String, String, String, String), AssignmentError> {
        let s: State = rules.parse(ppn).expect("position");
        let (next, report) =
            rules.resolve_combat(&s, &assignment(rules, athens), &assignment(rules, sparta))?;
        let b = rules.board();
        let group = |g| match g {
            Group::Front => 'F',
            Group::Side => 'S',
            Group::Rear => 'R',
        };
        let strikes: Vec<String> = report
            .strikes()
            .iter()
            .map(|st| {
                format!(
                    "{}>{}:{}{}",
                    b.name(st.attacker),
                    b.name(st.defender),
                    group(st.group),
                    st.attack
                )
            })
            .collect();
        let hits: Vec<String> =
            report.hits().iter().map(|h| format!("{}:{}", b.name(h.defender), h.damage)).collect();
        let removed: Vec<String> =
            report.removed().iter().map(|t| b.name(*t).to_string()).collect();
        Ok((rules.show(&next).to_string(), strikes.join(" "), hits.join(" "), removed.join(" ")))
    }

    #[test]
    fn the_worked_example_combat() {
        // Spec 3.9: e5 takes 1 against front armor 1 and lives; e5, striking at 3 from the centre, beats
        // e4's front armor of 2 by 1; f6 takes 1 in its side.
        let (next, strikes, hits, removed) = resolve(AFTER, "A: g6>f6", "S: e5>e4").unwrap();
        assert_eq!(
            next,
            "S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N3 AHg6NW4 SHe5S1 SHc6S4 SHd6S4 SHf6S3 SHg7S4 SHe8S3"
        );
        assert_eq!(strikes, "d4>e5:F2 e4>e5:F2 e5>e4:F6 g6>f6:S2 g7>g6:F2");
        assert_eq!(hits, "e4:1 e5:1 f6:1 g6:0");
        assert_eq!(removed, "");
    }

    #[test]
    fn strikes_are_simultaneous() {
        // e5 and e6, each supported twice, strike each other's front against armor 1, e6 at 2 and e5 at
        // 3 from the centre: both fall, and each still strikes, because everything is judged before any
        // damage.
        let (next, strikes, hits, removed) =
            resolve("A C 7 0-0 AHd4N4 AHe4N4 AHe5N1 SHe6S1 SHe7S4 SHf7S4", "", "").unwrap();
        assert_eq!(strikes, "e5>e6:F6 e6>e5:F4");
        assert_eq!(hits, "e5:1 e6:2");
        assert_eq!(removed, "e5 e6");
        assert_eq!(next, "S M 8 0-0 AHd4N4 AHe4N4 SHe7S4 SHf7S4");
    }

    /// Game 5's turn 32 of Diogenes v0.2 against himself under rules v3 (design-v4): e6 and f6 strike
    /// e5's front, which its wall with f5 gives armor 2, and d5 strikes its side. Under the weakest
    /// direction the side's armor meets all three, 3. Under v4 the front blocks its 2, and the side lets
    /// 1 through: e5, with 1 health, falls either way. f6 takes 1 on its front both ways.
    #[test]
    fn under_v4_each_direction_meets_its_own_armor() {
        let turn_32 = "S C 32 0-0 AHb1N4* AHc1N4* AHd1N4* AHc2NE4 AHd2N4* AHe2NW4 AHd3SE4 AHe4N2 AHe5N1 AHf5NW4 SHd5SE4 SHe6S3 SHf6S3 SHe7NE4 SHe8SE4* SHg8SW4 SHf9S4* SHg9S4* SHh9S4*";
        for (tally, hits) in
            [(TallyRule::Weakest, "e5:3 f6:1"), (TallyRule::Direction, "e5:1 f6:1")]
        {
            let rules =
                Ruleset::new(crate::ruleset::Params { tally, ..Default::default() }).unwrap();
            let (_, strikes, got, removed) =
                resolve_in(&rules, turn_32, "A: e5>f6", "S: f6>e5").unwrap();
            assert_eq!(strikes, "d5>e5:S2 e5>f6:F5 f5>f6:F2 e6>e5:F2 f6>e5:F2", "{tally:?}");
            assert_eq!(got, hits, "{tally:?}");
            assert_eq!(removed, "e5", "{tally:?}");
        }
    }

    #[test]
    fn two_strikes_on_one_front_combine() {
        // e6 and f6 each strike e5's front at 1: together they beat its armor of 1 by 1. Turned in, f6
        // walls e6, whose front armor of 2 stops e5's strike, 2 with the centre's bonus.
        let (next, strikes, hits, removed) =
            resolve("S C 8 0-0 AHe5N4 SHe6S4 SHf6SW4", "A: e5>e6", "").unwrap();
        assert_eq!(strikes, "e5>e6:F4 e6>e5:F2 f6>e5:F2");
        assert_eq!(hits, "e5:1 e6:0");
        assert_eq!(removed, "");
        assert_eq!(next, "A M 9 0-0 AHe5N3 SHe6S4 SHf6SW4");
    }

    #[test]
    fn one_side_is_validated_on_its_own() {
        use AssignmentError::{BadTarget, Missing, Unexpected, WrongPhase};
        let rules = Ruleset::default();
        let t = |n: &str| rules.board().parse_tile(n).unwrap();
        let s: State = rules.parse(AFTER).unwrap();
        let check = |side, text| rules.validate_assignment(&s, side, &assignment(&rules, text));
        assert_eq!(check(Side::Athens, "A: g6>f6"), Ok(()));
        assert_eq!(check(Side::Sparta, "S: e5>d4"), Ok(()));
        assert_eq!(check(Side::Athens, ""), Err(Missing { side: Side::Athens, striker: t("g6") }));
        assert_eq!(
            check(Side::Athens, "A: g6>e5"),
            Err(BadTarget { side: Side::Athens, striker: t("g6"), target: t("e5") })
        );
        assert_eq!(
            check(Side::Sparta, "S: e5>e4 g7>g6"),
            Err(Unexpected { side: Side::Sparta, striker: t("g7") }),
            "g7 has only one option"
        );
        let before = rules
            .parse::<State>(&AFTER.replacen("A C", "A M", 1).replace("AHg6NW4", "AHg5N4"))
            .unwrap();
        assert_eq!(
            rules.validate_assignment(&before, Side::Athens, &Assignment::new()),
            Err(WrongPhase)
        );
    }

    #[test]
    fn assignments_must_fit_the_combat() {
        use AssignmentError::{BadTarget, Missing, Unexpected, WrongPhase};
        let rules = Ruleset::default();
        let t = |n: &str| rules.board().parse_tile(n).unwrap();
        let (athens, sparta) = (Side::Athens, Side::Sparta);
        assert_eq!(resolve(AFTER, "", "S: e5>e4"), Err(Missing { side: athens, striker: t("g6") }));
        assert_eq!(
            resolve(AFTER, "A: h7>g7", "S: e5>e4"),
            Err(Missing { side: athens, striker: t("g6") }),
            "a pick beyond the chooser leaves it without one"
        );
        assert_eq!(
            resolve(AFTER, "A: d4>e5 g6>f6", "S: e5>e4"),
            Err(Unexpected { side: athens, striker: t("d4") }),
            "d4 has only one option"
        );
        assert_eq!(
            resolve(AFTER, "A: e5>e4 g6>f6", "S: e5>e4"),
            Err(Unexpected { side: athens, striker: t("e5") }),
            "e5 is Sparta's"
        );
        assert_eq!(
            resolve(AFTER, "A: g6>f6 h7>g7", "S: e5>e4"),
            Err(Unexpected { side: athens, striker: t("h7") }),
            "a pick left over after every chooser"
        );
        assert_eq!(
            resolve(AFTER, "A: g6>e5", "S: e5>e4"),
            Err(BadTarget { side: athens, striker: t("g6"), target: t("e5") })
        );
        assert_eq!(resolve(AFTER, "A: g6>f6", ""), Err(Missing { side: sparta, striker: t("e5") }));
        let before = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";
        assert_eq!(resolve(before, "", ""), Err(WrongPhase));
    }
}

#[cfg(test)]
mod laws {
    use proptest::prelude::*;

    use super::*;
    use crate::assignment::Pick;
    use crate::testing::arb_state;

    /// Each side's picks for `s`'s combat: bit `i` of `bits` sends striker `i`, if it has two
    /// options, left (0) or right (1).
    fn assignments(rules: &Ruleset, s: &State, bits: u32) -> [Assignment; 2] {
        let mut out = [Assignment::new(), Assignment::new()];
        for (i, st) in rules.strikers(s).as_slice().iter().enumerate() {
            if let Options::Two { left, right } = st.options {
                let target = if (bits >> i) & 1 == 0 { left } else { right };
                assert!(out[st.side.index()].insert(Pick { striker: st.tile, target }));
            }
        }
        out
    }

    proptest! {
        #[test]
        fn resolve_commutes_with_every_symmetry(s in arb_state(), bits in any::<u32>()) {
            let rules = Ruleset::default();
            let board = rules.board();
            let s = State { phase: Phase::Combat, ..s };
            let [athens, sparta] = assignments(&rules, &s, bits);
            let (next, report) = rules.resolve_combat(&s, &athens, &sparta).unwrap();
            for g in Sym::ALL {
                prop_assert_eq!(
                    rules.resolve_combat(&s.map(g, board), &athens.map(g, board), &sparta.map(g, board)),
                    Ok((next.map(g, board), report.map(g, board))),
                    "{:?}", g
                );
            }
        }
    }
}

#[cfg(test)]
mod tally_tests {
    use proptest::prelude::*;

    use super::*;
    use crate::hex::Group::{Front, Rear, Side};

    fn t() -> Tile {
        Ruleset::default().board().parse_tile("e5").unwrap()
    }

    /// The tally as (attack, armor, damage), under the weakest direction.
    fn of(strikes: &[(Group, u8)], armor: u8, breadth: u8) -> Option<(u16, i8, u8)> {
        under(TallyRule::Weakest, strikes, armor, breadth)
    }

    /// The tally as (attack, armor, damage), each direction against its own armor (design-v4 A1).
    fn per_direction(strikes: &[(Group, u8)], armor: u8, breadth: u8) -> Option<(u16, i8, u8)> {
        under(TallyRule::Direction, strikes, armor, breadth)
    }

    fn under(
        rule: TallyRule,
        strikes: &[(Group, u8)],
        armor: u8,
        breadth: u8,
    ) -> Option<(u16, i8, u8)> {
        tally(t(), strikes.iter().copied(), armor, breadth, rule)
            .map(|h| (h.attack, h.armor, h.damage))
    }

    #[test]
    fn a_lone_strike() {
        // Attack 1 is 2 half-points: 0 to the front (armor 1), 1 to a side (0), 2 to the rear (−1).
        assert_eq!(
            tally(t(), [(Front, 2)], 0, 0, TallyRule::Weakest),
            Some(Hit { defender: t(), attack: 2, armor: 1, damage: 0 })
        );
        assert_eq!(of(&[(Side, 2)], 0, 0), Some((2, 0, 1)));
        assert_eq!(of(&[(Rear, 2)], 0, 0), Some((2, -1, 2)));
        assert_eq!(of(&[], 0, 0), None, "no strikes, no hit");
    }

    #[test]
    fn strikes_add_up_against_the_weakest_direction() {
        assert_eq!(of(&[(Front, 2), (Front, 2)], 0, 0), Some((4, 1, 1)), "two beat one");
        assert_eq!(of(&[(Front, 2), (Front, 2)], 0, 2), Some((4, 3, 0)), "a wall on both flanks");
        assert_eq!(of(&[(Front, 2), (Side, 2)], 0, 2), Some((4, 0, 2)), "the side is weaker");
        assert_eq!(
            of(&[(Side, 2), (Rear, 2), (Front, 2)], 0, 1),
            Some((6, -1, 4)),
            "the rear is weakest"
        );
        assert_eq!(of(&[(Side, 2)], 0, 2), Some((2, 0, 1)), "breadth guards only the front");
        assert_eq!(of(&[(Side, 2)], 2, 0), Some((2, 2, 0)), "the defender's own armor counts");
    }

    #[test]
    fn by_direction_each_direction_meets_its_own_armor() {
        // Strikes that all land one way meet one armor, as under the weakest direction.
        assert_eq!(per_direction(&[(Front, 2), (Front, 2)], 0, 0), Some((4, 1, 1)));
        // Front and side: the front's 2 half-points against armor 1 leave 0, the side's 2 against 0
        // leave 2, so 1. The weakest direction gives 2.
        assert_eq!(per_direction(&[(Front, 2), (Side, 2)], 0, 0), Some((4, 0, 1)));
        // Front and rear: 0 from the front, and the rear's 2 against −1 leave 4, so 2. The weakest gives 3.
        assert_eq!(per_direction(&[(Front, 2), (Rear, 2)], 0, 0), Some((4, -1, 2)));
        // Turn 32: two on a front of armor 2, a wall on one flank, leave 0, and one on the side 2, so 1.
        assert_eq!(per_direction(&[(Front, 2), (Front, 2), (Side, 2)], 0, 1), Some((6, 0, 1)));
        // The owner's reading of it, with no wall: the front blocks 1 of its 2, and the side none.
        assert_eq!(per_direction(&[(Front, 2), (Front, 2), (Side, 2)], 0, 0), Some((6, 0, 2)));
        // Breadth guards only the front, and the defender's own armor counts in every direction: 2 on a
        // side against 1 leave 0, and 2 on the rear against 0 leave 2. The hit's armor is the rear's.
        assert_eq!(per_direction(&[(Side, 2), (Rear, 2)], 1, 3), Some((4, 0, 1)));
    }

    #[test]
    fn by_direction_the_leftovers_are_added_before_rounding() {
        // 1½ on the front against 1 leaves ½, and 1½ on a side against 0 leaves 1½: 2 in all, where
        // rounding each direction apart would give 0 + 1.
        assert_eq!(per_direction(&[(Front, 3), (Side, 3)], 0, 0), Some((6, 0, 2)));
        assert_eq!(per_direction(&[(Front, 3)], 0, 0), Some((3, 1, 0)), "½ alone rounds down");
    }

    #[test]
    fn half_points_round_down() {
        // 1½ against front armor 1 is ½, so 0; 2½ is 1½, so 1.
        assert_eq!(of(&[(Front, 3)], 0, 0), Some((3, 1, 0)));
        assert_eq!(of(&[(Front, 5)], 0, 0), Some((5, 1, 1)));
        assert_eq!(of(&[(Front, 3), (Front, 3)], 0, 0), Some((6, 1, 2)));
    }

    #[test]
    fn the_largest_tally_the_ruleset_allows() {
        // Six rear strikes, each of attack 9 with 6 supporters at 4 half-points, 18 + 24 = 42, and one
        // of them from the centre, 4 more.
        let mut strikes = [(Rear, 42); 6];
        strikes[5].1 = 46;
        assert_eq!(of(&strikes, 0, 0), Some((256, -1, 129)));
        // The strongest front: armor 8, + 1, + breadth 3 on each flank.
        assert_eq!(of(&[(Front, 2)], 8, 6), Some((2, 15, 0)));
    }

    fn arb_strike() -> impl Strategy<Value = (Group, u8)> {
        (prop_oneof![Just(Front), Just(Side), Just(Rear)], 2u8..=46)
    }

    proptest! {
        /// Another strike never lowers the damage, and the order of the strikes never matters, under
        /// either tally.
        #[test]
        fn more_strikes_never_do_less(
            strikes in proptest::collection::vec(arb_strike(), 0..6),
            extra in arb_strike(),
            armor in 0u8..=8,
            breadth in 0u8..=6,
        ) {
            for rule in [TallyRule::Weakest, TallyRule::Direction] {
                let before = under(rule, &strikes, armor, breadth).map_or(0, |(_, _, d)| d);
                let mut more = strikes.clone();
                more.push(extra);
                let after = under(rule, &more, armor, breadth).unwrap();
                prop_assert!(after.2 >= before);
                more.reverse();
                prop_assert_eq!(under(rule, &more, armor, breadth), Some(after));
            }
        }

        /// Each direction against its own armor never does more than the weakest direction against all,
        /// and does the same when every strike lands one way; the attack and the armor reported agree
        /// (design-v4 M5).
        #[test]
        fn by_direction_never_does_more_than_the_weakest_direction(
            strikes in proptest::collection::vec(arb_strike(), 0..8),
            armor in 0u8..=8,
            breadth in 0u8..=6,
        ) {
            let weakest = of(&strikes, armor, breadth);
            let direction = per_direction(&strikes, armor, breadth);
            prop_assert_eq!(weakest.map(|h| (h.0, h.1)), direction.map(|h| (h.0, h.1)));
            if let (Some(w), Some(d)) = (weakest, direction) {
                prop_assert!(d.2 <= w.2, "{:?}: {} against {}", strikes, d.2, w.2);
                if strikes.windows(2).all(|pair| pair[0].0 == pair[1].0) {
                    prop_assert_eq!(d.2, w.2);
                }
            }
        }
    }
}
