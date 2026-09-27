//! Focus or split (design-diogenes 1.4): one player spreads its strikes or not, and the damage stays.

use crate::game::{Game, Node};

/// The soldiers' attacks, by player then soldier: the first player's two strike for 1 each, and the
/// second player's X for 2 and Y for 1.
const ATTACK: [[u8; 2]; 2] = [[1, 1], [2, 1]];

/// The first player's two soldiers, of health 3, face the second player's X, of health 2, and Y, of
/// health 1.
///
/// Each round every living soldier of the first player picks a living enemy to strike. Bit j of its
/// option is the target of its j-th living soldier: 0 for the first living enemy and 1 for the second.
/// With a single enemy left it has one option. The second player's soldiers always strike the first
/// player's first living soldier, so the second player never chooses. Damage stays. A player with no
/// soldiers left loses, and if both lose their last soldiers together it is a draw.
///
/// **Its value is +1, by option 0, 1 or 2.** Round 1 costs the first player its first soldier whatever
/// it picks, 3 damage from X and Y. Its options:
/// - 0, both at X: X falls, and the health-3 soldier then beats Y: +1;
/// - 1 and 2, split: Y falls and X drops to 1, then falls to the health-3 soldier: +1;
/// - 3, both at Y: Y falls and X is untouched at 2. Then both lose their last soldiers in round 3: 0.
///
/// After round 1 every option leaves one soldier a side, so a count of soldiers ties all four.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FocusOrSplit;

/// A position of focus or split.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FocusState {
    /// Each soldier's health, the first player's two first, then X and Y; 0 once a soldier has fallen.
    pub health: [[u8; 2]; 2],
}

impl FocusState {
    /// The start: the first player's soldiers at 3, X at 2 and Y at 1.
    pub const START: FocusState = FocusState { health: [[3, 3], [2, 1]] };

    /// The indices of `player`'s living soldiers, in order, and how many there are.
    fn living(self, player: usize) -> ([usize; 2], usize) {
        let mut at = [0; 2];
        let mut n = 0;
        for (i, &h) in self.health[player].iter().enumerate() {
            if h > 0 {
                at[n] = i;
                n += 1;
            }
        }
        (at, n)
    }

    /// The first player's options: two targets for each living soldier while both enemies live.
    fn options(self) -> u32 {
        let ((_, mine), (_, theirs)) = (self.living(0), self.living(1));
        if theirs == 2 { 1 << mine } else { 1 }
    }
}

impl Game for FocusOrSplit {
    type State = FocusState;
    /// Focus or split has no moves: every decision is a joint pick where one player chooses.
    type Action = u8;

    fn node(&self, s: &FocusState) -> Node {
        match (s.living(0).1, s.living(1).1) {
            (0, 0) => Node::Over(0.0),
            (_, 0) => Node::Over(1.0),
            (0, _) => Node::Over(-1.0),
            _ => Node::Joint([s.options(), 1]),
        }
    }

    fn actions(&self, _: &FocusState, out: &mut Vec<u8>) {
        out.clear();
    }

    fn play(&self, _: &FocusState, _: u8) -> Option<FocusState> {
        None
    }

    fn play_joint(&self, s: &FocusState, [option, second]: [u32; 2]) -> Option<FocusState> {
        if !matches!(self.node(s), Node::Joint(_)) || option >= s.options() || second != 0 {
            return None;
        }
        let ((mine, n_mine), (theirs, n_theirs)) = (s.living(0), s.living(1));
        let mut damage = [[0u8; 2]; 2];
        // The first player's strikes, each soldier at the target its bit names.
        for (j, &soldier) in mine[..n_mine].iter().enumerate() {
            let pick = if n_theirs == 2 { usize::from(option >> j & 1 == 1) } else { 0 };
            damage[1][theirs[pick]] += ATTACK[0][soldier];
        }
        // The second player's strikes, all at the first player's first living soldier.
        for &soldier in &theirs[..n_theirs] {
            damage[0][mine[0]] += ATTACK[1][soldier];
        }
        let mut next = *s;
        for (health, hit) in next.health.iter_mut().flatten().zip(damage.iter().flatten()) {
            *health = health.saturating_sub(*hit);
        }
        Some(next)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "the payoffs are exactly 1, 0 and -1")]
mod tests {
    use super::{FocusOrSplit, FocusState};
    use crate::game::{Game, Node};

    fn at(health: [[u8; 2]; 2]) -> FocusState {
        FocusState { health }
    }

    /// The exact value to the first player, where every pick after the first is forced.
    fn value(s: FocusState) -> f32 {
        match FocusOrSplit.node(&s) {
            Node::Over(payoff) => payoff,
            Node::Joint([1, 1]) => value(FocusOrSplit.play_joint(&s, [0, 0]).unwrap()),
            other => panic!("{other:?} at {s:?} is not forced"),
        }
    }

    #[test]
    fn the_first_round() {
        assert_eq!(FocusOrSplit.node(&FocusState::START), Node::Joint([4, 1]));
        let after = |option| FocusOrSplit.play_joint(&FocusState::START, [option, 0]).unwrap();
        // X and Y strike the first soldier for 3, which fells it.
        assert_eq!(after(0), at([[0, 3], [0, 1]]), "both at X");
        assert_eq!(after(1), at([[0, 3], [1, 0]]), "the first at Y, the second at X");
        assert_eq!(after(2), at([[0, 3], [1, 0]]), "the first at X, the second at Y");
        assert_eq!(after(3), at([[0, 3], [2, 0]]), "both at Y");
        for option in 0..4 {
            assert_eq!(FocusOrSplit.node(&after(option)), Node::Joint([1, 1]), "{option}");
        }
    }

    #[test]
    fn wasting_both_strikes_on_y_only_draws() {
        let values = [0, 1, 2, 3]
            .map(|o| value(FocusOrSplit.play_joint(&FocusState::START, [o, 0]).unwrap()));
        assert_eq!(values, [1.0, 1.0, 1.0, 0.0]);
        // Health 3 against X at 2, attack 2: 3 − 2 = 1 and 2 − 1 = 1, then both fall.
        assert_eq!(
            FocusOrSplit.play_joint(&at([[0, 3], [2, 0]]), [0, 0]),
            Some(at([[0, 1], [1, 0]]))
        );
        assert_eq!(
            FocusOrSplit.play_joint(&at([[0, 1], [1, 0]]), [0, 0]),
            Some(at([[0, 0], [0, 0]]))
        );
    }

    #[test]
    fn one_living_soldier_against_two_has_two_options() {
        let s = at([[0, 3], [2, 1]]);
        assert_eq!(FocusOrSplit.node(&s), Node::Joint([2, 1]));
        assert_eq!(FocusOrSplit.play_joint(&s, [1, 0]), Some(at([[0, 0], [2, 0]])), "at Y");
    }

    #[test]
    fn what_focus_or_split_does_not_offer_is_refused() {
        let s = FocusState::START;
        assert_eq!(FocusOrSplit.play_joint(&s, [4, 0]), None);
        assert_eq!(FocusOrSplit.play_joint(&s, [0, 1]), None, "the second player never chooses");
        assert_eq!(FocusOrSplit.play_joint(&at([[0, 0], [2, 1]]), [0, 0]), None, "a finished game");
        assert_eq!(FocusOrSplit.node(&at([[0, 0], [0, 0]])), Node::Over(0.0));
        assert_eq!(FocusOrSplit.play(&s, 0), None, "no moves");
        let mut actions = vec![7];
        FocusOrSplit.actions(&s, &mut actions);
        assert!(actions.is_empty());
    }
}
