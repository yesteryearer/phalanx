//! The combat preview (spec 6.3, 9.4): what an action would lead to, before anyone commits.

use crate::action::{Action, ActionError};
use crate::board::{Board, Tile};
use crate::combat::{Options, Strike};
use crate::list::List;
use crate::ruleset::Ruleset;
use crate::state::{MAX_PIECES, Occupancy, State};
use crate::symmetry::{Sym, Symmetric};

/// A striker with two options: the strike at each. Both strikes have the same attacker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Possible {
    /// The strike at its front-left enemy.
    pub left: Strike,
    /// The strike at its front-right enemy.
    pub right: Strike,
}

/// The damage a defender will take: from `min`, the tally of its certain strikes, to `max`, the tally
/// if every pending choice by either side falls on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Range {
    /// The defender's tile.
    pub defender: Tile,
    /// Certain damage.
    pub min: u8,
    /// Most possible damage.
    pub max: u8,
}

/// What an action would lead to in its combat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Preview {
    certain: List<Strike, { 2 * MAX_PIECES }>,
    possible: List<Possible, { 2 * MAX_PIECES }>,
    ranges: List<Range, { 2 * MAX_PIECES }>,
}

impl Preview {
    /// Strikes that will happen whatever anyone chooses, in attacker tile order.
    pub fn certain(&self) -> &[Strike] {
        self.certain.as_slice()
    }

    /// Strikers still to choose between two targets, in attacker tile order.
    pub fn possible(&self) -> &[Possible] {
        self.possible.as_slice()
    }

    /// Every defender's damage range, in defender tile order.
    pub fn ranges(&self) -> &[Range] {
        self.ranges.as_slice()
    }
}

impl Symmetric for Possible {
    fn map(&self, g: Sym, board: &Board) -> Possible {
        let [left, right] = [self.left, self.right].map(|s| s.map(g, board));
        // The mirror swaps front-left and front-right.
        if g.mirror() { Possible { left: right, right: left } } else { Possible { left, right } }
    }
}

impl Symmetric for Range {
    fn map(&self, g: Sym, board: &Board) -> Range {
        Range { defender: self.defender.map(g, board), ..*self }
    }
}

impl Symmetric for Preview {
    fn map(&self, g: Sym, board: &Board) -> Preview {
        let mut p = *self;
        for s in p.certain.as_mut_slice() {
            *s = s.map(g, board);
        }
        p.certain.as_mut_slice().sort_unstable_by_key(|s| s.attacker);
        for x in p.possible.as_mut_slice() {
            *x = x.map(g, board);
        }
        p.possible.as_mut_slice().sort_unstable_by_key(|x| x.left.attacker);
        for r in p.ranges.as_mut_slice() {
            *r = r.map(g, board);
        }
        p.ranges.as_mut_slice().sort_unstable_by_key(|r| r.defender);
        p
    }
}

impl Ruleset {
    /// The combat that `action` would lead to (spec 6.3): the pending combat after it.
    ///
    /// # Errors
    /// The same as [`Ruleset::apply_action`] for an action that is not legal.
    pub fn preview(&self, s: &State, action: Action) -> Result<Preview, ActionError> {
        Ok(self.pending(&self.apply_action(s, action)?))
    }

    /// The combat `s`'s board holds (spec 6.3): its certain strikes, its possible ones, and each
    /// defender's damage range. In phase C it is the pending combat; it is a plain query on the board
    /// in any phase, like [`Ruleset::strikers`].
    pub fn pending(&self, s: &State) -> Preview {
        let occ = Occupancy::new(s);
        let mut preview =
            Preview { certain: List::new(), possible: List::new(), ranges: List::new() };
        // Every strike that may land, and whether it is certain.
        let mut all: List<(Strike, bool), { 4 * MAX_PIECES }> = List::new();
        for st in self.strikers_in(&occ).as_slice() {
            let strike = |target| self.strike_in(&occ, st.tile, target);
            match st.options {
                Options::One(t) => {
                    if let Some(x) = strike(t) {
                        let _ = preview.certain.push(x);
                        let _ = all.push((x, true));
                    }
                }
                Options::Two { left, right } => {
                    if let (Some(left), Some(right)) = (strike(left), strike(right)) {
                        let _ = preview.possible.push(Possible { left, right });
                        let _ = all.push((left, false));
                        let _ = all.push((right, false));
                    }
                }
            }
        }
        all.as_mut_slice().sort_unstable_by_key(|(x, _)| x.defender);
        // A chooser's two targets differ, so each defender's extremes are reachable: every chooser
        // that can strike it does, or none does.
        for run in all.as_slice().chunk_by(|a, b| a.0.defender == b.0.defender) {
            let Some(&(first, _)) = run.first() else { continue };
            let damage = |certain_only: bool| {
                let strikes = run.iter().filter(|x| x.1 || !certain_only).map(|x| x.0);
                self.hit(&occ, first.defender, strikes).map_or(0, |h| h.damage)
            };
            let _ = preview.ranges.push(Range {
                defender: first.defender,
                min: damage(true),
                max: damage(false),
            });
        }
        preview
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::Group;

    /// The worked example (spec 3.9), Athens to move.
    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    fn text(rules: &Ruleset, s: Strike) -> String {
        let g = match s.group {
            Group::Front => 'F',
            Group::Side => 'S',
            Group::Rear => 'R',
        };
        format!(
            "{}>{}:{}{}",
            rules.board().name(s.attacker),
            rules.board().name(s.defender),
            g,
            s.attack
        )
    }

    /// The preview of `action` as three lines: certain strikes, possible ones, and damage ranges.
    fn show(ppn: &str, action: &str) -> (String, String, String) {
        let rules = Ruleset::default();
        let s: State = rules.parse(ppn).unwrap();
        let p = rules.preview(&s, rules.parse(action).unwrap()).unwrap();
        let b = rules.board();
        let certain: Vec<String> = p.certain().iter().map(|&x| text(&rules, x)).collect();
        let possible: Vec<String> = p
            .possible()
            .iter()
            .map(|x| {
                format!(
                    "{} {{{} | {}}}",
                    b.name(x.left.attacker),
                    text(&rules, x.left),
                    text(&rules, x.right)
                )
            })
            .collect();
        let ranges: Vec<String> = p
            .ranges()
            .iter()
            .map(|r| format!("{} {}-{}", b.name(r.defender), r.min, r.max))
            .collect();
        (certain.join(", "), possible.join(", "), ranges.join(", "))
    }

    #[test]
    fn the_worked_example_preview() {
        // Attack in half-points: e5 strikes at 3, on the centre, with f6 supporting it and g7
        // supporting f6.
        let (certain, possible, ranges) = show(Q39, "g5-g6:NW");
        assert_eq!(certain, "d4>e5:F2, e4>e5:F2, g7>g6:F2");
        assert_eq!(possible, "e5 {e5>e4:F6 | e5>d4:F6}, g6 {g6>f6:S2 | g6>g7:F2}");
        assert_eq!(
            ranges, "d4 0-0, e4 0-1, e5 1-1, f6 0-1, g6 0-0, g7 0-0",
            "the spec 11.2 badges"
        );
    }

    #[test]
    fn a_quiet_move() {
        let (certain, possible, ranges) = show(Q39, "f3:NE");
        assert_eq!(certain, "d4>e5:F2, e4>e5:F2");
        assert_eq!(possible, "e5 {e5>e4:F6 | e5>d4:F6}");
        assert_eq!(ranges, "d4 0-0, e4 0-1, e5 1-1");
    }

    #[test]
    fn pending_reads_the_board_in_any_phase() {
        // Turning f3 changes nothing on the board that strikes, so the quiet move's combat is the one
        // the position already holds.
        let rules = Ruleset::default();
        let s: State = rules.parse(Q39).unwrap();
        assert_eq!(Ok(rules.pending(&s)), rules.preview(&s, rules.parse("f3:NE").unwrap()));
    }

    #[test]
    fn an_illegal_action_is_refused_like_apply() {
        let rules = Ruleset::default();
        let s: State = rules.parse(Q39).unwrap();
        let a: Action = rules.parse("b3-c4:N").unwrap();
        assert_eq!(rules.preview(&s, a), Err(rules.apply_action(&s, a).unwrap_err()));
    }

    #[test]
    fn the_mirror_swaps_the_two_options() {
        // g6 facing NW mirrors to d6 facing NE, where g7's image e7 is now front-left.
        let rules = Ruleset::default();
        let b = rules.board();
        let t = |n: &str| b.parse_tile(n).unwrap();
        let strike = |attacker, defender, group| Strike {
            attacker: t(attacker),
            defender: t(defender),
            group,
            attack: 2,
        };
        let g6 = Possible {
            left: strike("g6", "f6", Group::Side),
            right: strike("g6", "g7", Group::Front),
        };
        assert_eq!(
            g6.map(Sym::MIRROR, b),
            Possible {
                left: strike("d6", "e7", Group::Front),
                right: strike("d6", "e6", Group::Side)
            }
        );
        let range = Range { defender: t("f6"), min: 0, max: 1 };
        assert_eq!(range.map(Sym::MIRROR, b), Range { defender: t("e6"), ..range });
    }

    #[test]
    fn realised_damage_stays_within_the_ranges_and_reaches_both_ends() {
        use crate::assignment::{Assignment, Pick};
        let rules = Ruleset::default();
        let s: State = rules.parse(Q39).unwrap();
        for text in ["g5-g6:NW", "f3:NE", "c4-c5:N", "d4-d5:N"] {
            let action: Action = rules.parse(text).unwrap();
            let p = rules.preview(&s, action).unwrap();
            let combat = rules.apply_action(&s, action).unwrap();
            let choosers = p.possible();
            let mut seen_min = vec![false; p.ranges().len()];
            let mut seen_max = vec![false; p.ranges().len()];
            for mask in 0u32..(1 << choosers.len()) {
                let mut picks = [Assignment::new(), Assignment::new()];
                for (i, x) in choosers.iter().enumerate() {
                    let side = combat.piece_at(x.left.attacker).unwrap().0;
                    let target =
                        if (mask >> i) & 1 == 0 { x.left.defender } else { x.right.defender };
                    assert!(picks[side.index()].insert(Pick { striker: x.left.attacker, target }));
                }
                let (_, report) = rules.resolve_combat(&combat, &picks[0], &picks[1]).unwrap();
                for (i, r) in p.ranges().iter().enumerate() {
                    let dealt = report
                        .hits()
                        .iter()
                        .find(|h| h.defender == r.defender)
                        .map_or(0, |h| h.damage);
                    assert!(r.min <= dealt && dealt <= r.max, "{text}: {r:?} dealt {dealt}");
                    seen_min[i] |= dealt == r.min;
                    seen_max[i] |= dealt == r.max;
                }
            }
            assert!(
                seen_min.iter().all(|&b| b) && seen_max.iter().all(|&b| b),
                "{text}: both ends reached"
            );
        }
    }
}

#[cfg(test)]
mod laws {
    use proptest::prelude::*;

    use super::*;
    use crate::state::Phase;
    use crate::testing::arb_state;

    proptest! {
        #[test]
        fn preview_commutes_with_every_symmetry(s in arb_state()) {
            let rules = Ruleset::default();
            let board = rules.board();
            let s = State { phase: Phase::Move, ..s };
            for action in rules.legal_actions(&s) {
                let preview = rules.preview(&s, action).unwrap();
                for g in Sym::ALL {
                    prop_assert_eq!(
                        rules.preview(&s.map(g, board), action.map(g, board)),
                        Ok(preview.map(g, board)),
                        "{:?} {}", g, rules.show(&action)
                    );
                }
            }
        }
    }
}
