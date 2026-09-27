//! Heavy pennies (design-diogenes 1.4): matching pennies where the losses are health, and they stay.

use crate::game::{Game, Node};

/// Pennies with health, 2 each at the start.
///
/// Each round both players pick heads (0) or tails (1) blind. Both heads costs the second player 2 health,
/// both tails costs it 1, and a mismatch costs the first player 1. A player at 0 loses.
///
/// Every position needs a mix, and the mix changes with the damage:
///
/// | Health, first and second | Value | Both play heads |
/// |---|---|---|
/// | 2, 2 | 7/39 | 5/13 |
/// | 1, 2 | −1/3 | 1/3 |
/// | 2, 1 | 1/2 | 1/2 |
/// | 1, 1 | 0 | 1/2 |
///
/// At 2, 2 the table is [[1, V(1, 2)], [V(1, 2), V(2, 1)]] = [[1, −1/3], [−1/3, 1/2]], with no saddle
/// point. Its value is (ad − bc) / (a + d − b − c) = (1/2 − 1/9) / (13/6) = 7/39, and heads' share is
/// (d − c) / (a + d − b − c) = 5/13, for either player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeavyPennies;

/// A position of heavy pennies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HeavyPenniesState {
    /// Each player's health, the first player's first.
    pub health: [u8; 2],
}

impl HeavyPenniesState {
    /// The start: health 2 each.
    pub const START: HeavyPenniesState = HeavyPenniesState { health: [2, 2] };
}

impl Game for HeavyPennies {
    type State = HeavyPenniesState;
    /// Heavy pennies has no moves: every decision is a joint pick.
    type Action = u8;

    fn node(&self, s: &HeavyPenniesState) -> Node {
        match s.health {
            [_, 0] => Node::Over(1.0),
            [0, _] => Node::Over(-1.0),
            _ => Node::Joint([2, 2]),
        }
    }

    fn actions(&self, _: &HeavyPenniesState, out: &mut Vec<u8>) {
        out.clear();
    }

    fn play(&self, _: &HeavyPenniesState, _: u8) -> Option<HeavyPenniesState> {
        None
    }

    fn play_joint(&self, s: &HeavyPenniesState, picks: [u32; 2]) -> Option<HeavyPenniesState> {
        if self.node(s) != Node::Joint([2, 2]) {
            return None;
        }
        let [first, second] = s.health;
        let health = match picks {
            [0, 0] => [first, second.saturating_sub(2)],
            [1, 1] => [first, second.saturating_sub(1)],
            [0, 1] | [1, 0] => [first.saturating_sub(1), second],
            _ => return None,
        };
        Some(HeavyPenniesState { health })
    }
}

#[cfg(test)]
mod tests {
    use super::{HeavyPennies, HeavyPenniesState};
    use crate::game::{Game, Node};

    /// A fraction in lowest terms, with a positive denominator, for exact values.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Q(i64, i64);

    impl Q {
        fn new(n: i64, d: i64) -> Q {
            let g = gcd(n.abs(), d.abs()).max(1);
            let sign = if d < 0 { -1 } else { 1 };
            Q(sign * n / g, sign * d / g)
        }
        fn add(self, o: Q) -> Q {
            Q::new(self.0 * o.1 + o.0 * self.1, self.1 * o.1)
        }
        fn sub(self, o: Q) -> Q {
            self.add(Q(-o.0, o.1))
        }
        fn mul(self, o: Q) -> Q {
            Q::new(self.0 * o.0, self.1 * o.1)
        }
        fn div(self, o: Q) -> Q {
            Q::new(self.0 * o.1, self.1 * o.0)
        }
    }

    fn gcd(a: i64, b: i64) -> i64 {
        if b == 0 { a } else { gcd(b, a % b) }
    }

    fn at(first: u8, second: u8) -> HeavyPenniesState {
        HeavyPenniesState { health: [first, second] }
    }

    /// The exact value to the first player and the first player's share of heads, by backward induction:
    /// each position's 2 × 2 table of its children's values, solved exactly. Every table here has no
    /// saddle point, which the solver checks.
    fn solve(s: HeavyPenniesState) -> (Q, Q) {
        if let Node::Over(payoff) = HeavyPennies.node(&s) {
            return (Q::new(if payoff > 0.0 { 1 } else { -1 }, 1), Q(0, 1));
        }
        let child = |picks| solve(HeavyPennies.play_joint(&s, picks).unwrap()).0;
        // The table [[heads, heads], [heads, tails]; [tails, heads], [tails, tails]].
        let (hh, ht, th, tt) = (child([0, 0]), child([0, 1]), child([1, 0]), child([1, 1]));
        let below = |x: Q, y: Q| x.0 * y.1 < y.0 * x.1;
        // No saddle point: each player's best reply to a pure pick of the other is the other pick.
        assert!(
            below(th, hh) && below(ht, tt) && below(ht, hh) && below(th, tt),
            "{s:?} has a saddle point"
        );
        let den = hh.add(tt).sub(ht).sub(th);
        (hh.mul(tt).sub(ht.mul(th)).div(den), tt.sub(th).div(den))
    }

    #[test]
    fn a_round_costs_health() {
        let s = HeavyPenniesState::START;
        assert_eq!(HeavyPennies.node(&s), Node::Joint([2, 2]));
        assert_eq!(HeavyPennies.play_joint(&s, [0, 0]), Some(at(2, 0)), "both heads: 2");
        assert_eq!(HeavyPennies.play_joint(&s, [1, 1]), Some(at(2, 1)), "both tails: 1");
        assert_eq!(HeavyPennies.play_joint(&s, [0, 1]), Some(at(1, 2)), "a mismatch");
        assert_eq!(HeavyPennies.play_joint(&s, [1, 0]), Some(at(1, 2)));
        assert_eq!(HeavyPennies.node(&at(2, 0)), Node::Over(1.0));
        assert_eq!(HeavyPennies.node(&at(0, 1)), Node::Over(-1.0));
    }

    #[test]
    fn the_mix_changes_with_the_damage() {
        assert_eq!(solve(at(1, 1)), (Q(0, 1), Q(1, 2)));
        assert_eq!(solve(at(2, 1)), (Q(1, 2), Q(1, 2)));
        assert_eq!(solve(at(1, 2)), (Q(-1, 3), Q(1, 3)));
        assert_eq!(solve(HeavyPenniesState::START), (Q(7, 39), Q(5, 13)));
    }

    #[test]
    fn what_heavy_pennies_does_not_offer_is_refused() {
        let s = HeavyPenniesState::START;
        assert_eq!(HeavyPennies.play_joint(&s, [2, 0]), None);
        assert_eq!(HeavyPennies.play_joint(&s, [0, 2]), None);
        assert_eq!(HeavyPennies.play_joint(&at(0, 2), [0, 0]), None, "a finished game");
        assert_eq!(HeavyPennies.play(&s, 0), None, "no moves");
        let mut actions = vec![7];
        HeavyPennies.actions(&s, &mut actions);
        assert!(actions.is_empty());
    }
}
