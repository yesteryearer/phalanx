//! The duel (design-diogenes 1.4): blind picks, and damage that stays.

use crate::game::{Game, Node};

/// Two soldiers a side, of health 2 and 1 at the start.
///
/// Each round both players pick blind which living enemy soldier to strike, and it takes 1 damage for
/// each living soldier of the player striking it. Damage stays. A player whose soldiers have all fallen
/// loses, and if both players' last soldiers fall together it is a draw. A player's options are the
/// enemy's living soldiers in order, so it has one option once a single enemy is left.
///
/// **Its value is 0.** Whatever the first picks are, each player loses one soldier, since each strikes
/// with 2; so a count of soldiers cannot tell the four combinations apart. What follows can: a soldier of
/// health 2 beats one of health 1, and two of equal health fall together. Both players hit the stronger
/// soldier, option 0, a saddle point worth 0:
///
/// | The first player's target | The second's: the health-2 soldier | The health-1 soldier |
/// |---|---|---|
/// | The health-2 soldier | 1 against 1: both fall, 0 | 2 against 1: +1 |
/// | The health-1 soldier | 1 against 2: −1 | 2 against 2: both fall a round later, 0 |
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Duel;

/// A position of the duel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DuelState {
    /// Each soldier's health, the first player's soldiers first; 0 once a soldier has fallen.
    pub health: [[u8; 2]; 2],
}

impl DuelState {
    /// The start: each player's soldiers at health 2 and 1.
    pub const START: DuelState = DuelState { health: [[2, 1], [2, 1]] };

    /// How many of `player`'s soldiers are alive: the attack it strikes with.
    fn living(self, player: usize) -> u8 {
        self.health[player].iter().map(|&h| u8::from(h > 0)).sum()
    }

    /// The soldier of `player` that is its `k`-th living one, if it has that many.
    fn nth_living(self, player: usize, k: u32) -> Option<usize> {
        let k = usize::try_from(k).ok()?;
        (0..2).filter(|&i| self.health[player][i] > 0).nth(k)
    }
}

impl Game for Duel {
    type State = DuelState;
    /// The duel has no moves: every decision is a joint pick.
    type Action = u8;

    fn node(&self, s: &DuelState) -> Node {
        match (s.living(0), s.living(1)) {
            (0, 0) => Node::Over(0.0),
            (_, 0) => Node::Over(1.0),
            (0, _) => Node::Over(-1.0),
            // Each player's options are the other's living soldiers.
            (first, second) => Node::Joint([u32::from(second), u32::from(first)]),
        }
    }

    fn actions(&self, _: &DuelState, out: &mut Vec<u8>) {
        out.clear();
    }

    fn play(&self, _: &DuelState, _: u8) -> Option<DuelState> {
        None
    }

    fn play_joint(&self, s: &DuelState, [a, b]: [u32; 2]) -> Option<DuelState> {
        if !matches!(self.node(s), Node::Joint(_)) {
            return None;
        }
        let (first_hits, second_hits) = (s.nth_living(1, a)?, s.nth_living(0, b)?);
        let (first_attack, second_attack) = (s.living(0), s.living(1));
        let mut next = *s;
        // Both strike from the same board: the damage lands together.
        next.health[1][first_hits] = next.health[1][first_hits].saturating_sub(first_attack);
        next.health[0][second_hits] = next.health[0][second_hits].saturating_sub(second_attack);
        Some(next)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "the duel's payoffs are exactly 1, 0 and -1")]
mod tests {
    use super::{Duel, DuelState};
    use crate::game::{Game, Node};

    fn at(health: [[u8; 2]; 2]) -> DuelState {
        DuelState { health }
    }

    /// The exact value to the first player, where every joint pick but the start's is forced.
    fn value(s: DuelState) -> f32 {
        match Duel.node(&s) {
            Node::Over(payoff) => payoff,
            Node::Joint([1, 1]) => value(Duel.play_joint(&s, [0, 0]).unwrap()),
            other => panic!("{other:?} at {s:?} is not forced"),
        }
    }

    #[test]
    fn every_first_round_costs_each_player_a_soldier() {
        assert_eq!(Duel.node(&DuelState::START), Node::Joint([2, 2]));
        let after = |picks| Duel.play_joint(&DuelState::START, picks).unwrap();
        // Each player strikes with 2, which fells either soldier.
        assert_eq!(after([0, 0]), at([[0, 1], [0, 1]]));
        assert_eq!(after([0, 1]), at([[2, 0], [0, 1]]));
        assert_eq!(after([1, 0]), at([[0, 1], [2, 0]]));
        assert_eq!(after([1, 1]), at([[2, 0], [2, 0]]));
        for picks in [[0, 0], [0, 1], [1, 0], [1, 1]] {
            assert_eq!(Duel.node(&after(picks)), Node::Joint([1, 1]), "{picks:?}");
        }
    }

    #[test]
    fn hitting_the_stronger_soldier_is_a_saddle_point_worth_0() {
        let table: Vec<Vec<f32>> = (0..2)
            .map(|a| {
                (0..2).map(|b| value(Duel.play_joint(&DuelState::START, [a, b]).unwrap())).collect()
            })
            .collect();
        assert_eq!(table, [[0.0, 1.0], [-1.0, 0.0]]);
        // Option 0 is best for the first player against either pick, and for the second against either.
        assert!(table[0][0] >= table[1][0] && table[0][1] >= table[1][1]);
        assert!(table[0][0] <= table[0][1] && table[1][0] <= table[1][1]);
    }

    #[test]
    fn the_rounds_that_follow() {
        // One against one at equal health: both strike at once and fall together.
        assert_eq!(Duel.play_joint(&at([[0, 1], [0, 1]]), [0, 0]), Some(at([[0, 0], [0, 0]])));
        assert_eq!(Duel.node(&at([[0, 0], [0, 0]])), Node::Over(0.0));
        // Health 2 against 1: the stronger survives on 1.
        assert_eq!(Duel.play_joint(&at([[2, 0], [0, 1]]), [0, 0]), Some(at([[1, 0], [0, 0]])));
        assert_eq!(Duel.node(&at([[1, 0], [0, 0]])), Node::Over(1.0));
        assert_eq!(Duel.node(&at([[0, 0], [1, 1]])), Node::Over(-1.0));
    }

    #[test]
    fn what_the_duel_does_not_offer_is_refused() {
        let s = DuelState::START;
        assert_eq!(Duel.play_joint(&s, [2, 0]), None, "two living enemies");
        assert_eq!(Duel.play_joint(&s, [0, 2]), None);
        assert_eq!(Duel.play_joint(&at([[0, 1], [0, 1]]), [1, 0]), None, "one living enemy");
        assert_eq!(Duel.play_joint(&at([[0, 0], [1, 1]]), [0, 0]), None, "a finished duel");
        assert_eq!(Duel.play(&s, 0), None, "no moves");
        let mut actions = vec![7];
        Duel.actions(&s, &mut actions);
        assert!(actions.is_empty());
    }
}
