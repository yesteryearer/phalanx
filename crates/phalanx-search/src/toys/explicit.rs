//! Games given as tables of spots (spec 6.7), and four named toys with their values.

use crate::game::{Game, Node, Player};

/// A position of a game given as a table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// The player picks a child: action `i` leads to spot `children[i]`.
    Move(Player, &'static [u16]),
    /// Both players pick blind, each an option below its count. Picks `(a, b)` lead to spot
    /// `children[a · n₁ + b]`, where `n₁` is the second player's count: the table runs row by row.
    Joint([u32; 2], &'static [u16]),
    /// The game is over, with the first player's payoff.
    Over(f32),
}

/// A game given as a table of spots, the root first. The state is a spot's index, and an action the
/// index of a child. An index outside the table is a finished game with payoff 0, so `node` answers for
/// every state; `play` and `play_joint` give `None` for anything the spot does not offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Explicit(pub &'static [Spot]);

impl Explicit {
    fn spot(&self, s: u16) -> Spot {
        self.0.get(usize::from(s)).copied().unwrap_or(Spot::Over(0.0))
    }
}

impl Game for Explicit {
    /// The index of a spot.
    type State = u16;
    /// The index of a child of the spot.
    type Action = u16;

    fn node(&self, s: &u16) -> Node {
        match self.spot(*s) {
            Spot::Move(player, _) => Node::Move(player),
            Spot::Joint(counts, _) => Node::Joint(counts),
            Spot::Over(payoff) => Node::Over(payoff),
        }
    }

    fn actions(&self, s: &u16, out: &mut Vec<u16>) {
        out.clear();
        if let Spot::Move(_, children) = self.spot(*s) {
            out.extend((0..children.len()).filter_map(|i| u16::try_from(i).ok()));
        }
    }

    fn play(&self, s: &u16, a: u16) -> Option<u16> {
        match self.spot(*s) {
            Spot::Move(_, children) => children.get(usize::from(a)).copied(),
            Spot::Joint(..) | Spot::Over(_) => None,
        }
    }

    fn play_joint(&self, s: &u16, [a, b]: [u32; 2]) -> Option<u16> {
        match self.spot(*s) {
            Spot::Joint([n0, n1], children) if a < n0 && b < n1 => {
                let at = u64::from(a) * u64::from(n1) + u64::from(b);
                children.get(usize::try_from(at).ok()?).copied()
            }
            Spot::Move(..) | Spot::Joint(..) | Spot::Over(_) => None,
        }
    }
}

/// A minimax tree whose value is 0.25, by the first player's second action, B.
///
/// The first player picks A, B or C. Then the second picks: after A, +1 or −1; after B, 0.25 or 0.5;
/// after C, 0.75, −0.25 or 1. The second player answers A with −1, B with 0.25 and C with −0.25, so B is
/// best. A search that averaged would pick C, whose payoffs have the highest mean, 0.5.
pub const MINIMAX: Explicit = Explicit(&[
    Spot::Move(Player::First, &[1, 2, 3]),
    Spot::Move(Player::Second, &[4, 5]),
    Spot::Move(Player::Second, &[6, 7]),
    Spot::Move(Player::Second, &[8, 9, 10]),
    Spot::Over(1.0),
    Spot::Over(-1.0),
    Spot::Over(0.25),
    Spot::Over(0.5),
    Spot::Over(0.75),
    Spot::Over(-0.25),
    Spot::Over(1.0),
]);

/// Matching pennies: both players pick heads or tails blind, and the first wins 1 when they match and
/// loses 1 when they do not. The value is 0, and both mix ½ and ½.
pub const PENNIES: Explicit =
    Explicit(&[Spot::Joint([2, 2], &[1, 2, 2, 1]), Spot::Over(1.0), Spot::Over(-1.0)]);

/// Rock, paper, scissors with a heavier rock: rock beats scissors for 1, and paper beats rock and
/// scissors beat paper for ½. The first player's payoffs by row are R (0, −½, 1), P (½, 0, −½) and
/// S (−1, ½, 0).
///
/// The value is 0, and both mix rock ¼, paper ½ and scissors ¼: against that mix every pure reply pays
/// exactly 0. Rock's big win makes paper worth playing half the time.
pub const BIASED_RPS: Explicit = Explicit(&[
    Spot::Joint([3, 3], &[1, 2, 3, 4, 1, 2, 5, 4, 1]),
    Spot::Over(0.0),
    Spot::Over(-0.5),
    Spot::Over(1.0),
    Spot::Over(0.5),
    Spot::Over(-1.0),
]);

/// A move, then a joint pick: its value is 0, by R.
///
/// The first player picks L, M or R:
/// - L leads to a joint pick with payoffs [[−½, 1], [−¾, ¾]]. The first row dominates, and the second
///   player then takes −½, so L is worth −½.
/// - M leads to a pick for the second player alone, between ¼ and −¼, so M is worth −¼.
/// - R leads to matching pennies for ½, worth 0.
///
/// A search that averaged the joint picks would pick L, whose payoffs have the highest mean, ⅛.
pub const MOVE_THEN_JOINT: Explicit = Explicit(&[
    Spot::Move(Player::First, &[1, 2, 3]),
    Spot::Joint([2, 2], &[4, 5, 6, 7]),
    Spot::Joint([1, 2], &[8, 9]),
    Spot::Joint([2, 2], &[10, 11, 11, 10]),
    Spot::Over(-0.5),
    Spot::Over(1.0),
    Spot::Over(-0.75),
    Spot::Over(0.75),
    Spot::Over(0.25),
    Spot::Over(-0.25),
    Spot::Over(0.5),
    Spot::Over(-0.5),
]);

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "the payoffs and mixes are exact binary fractions, so the sums are exact"
)]
mod tests {
    use super::{BIASED_RPS, Explicit, MINIMAX, MOVE_THEN_JOINT, PENNIES, Spot};
    use crate::game::{Game, Node, Player};

    /// The exact value to the first player of a spot whose subtree has no joint picks.
    fn negamax(toy: Explicit, s: u16) -> f32 {
        match toy.node(&s) {
            Node::Over(payoff) => payoff,
            Node::Move(player) => {
                let mut actions = Vec::new();
                toy.actions(&s, &mut actions);
                let values = actions.iter().map(|&a| negamax(toy, toy.play(&s, a).unwrap()));
                match player {
                    Player::First => values.fold(f32::NEG_INFINITY, f32::max),
                    Player::Second => values.fold(f32::INFINITY, f32::min),
                }
            }
            Node::Joint(_) => panic!("negamax covers moves only"),
        }
    }

    /// The first player's payoffs at a joint spot whose children are all finished, row by row.
    fn matrix(toy: Explicit, s: u16) -> Vec<Vec<f32>> {
        let Node::Joint([rows, cols]) = toy.node(&s) else { panic!("spot {s} is not joint") };
        (0..rows)
            .map(|a| {
                (0..cols)
                    .map(|b| match toy.node(&toy.play_joint(&s, [a, b]).unwrap()) {
                        Node::Over(payoff) => payoff,
                        other => panic!("({a}, {b}) leads to {other:?}"),
                    })
                    .collect()
            })
            .collect()
    }

    /// Whether mixes `x` for the first player and `y` for the second are an equilibrium of value `v`:
    /// every pure reply to the other's mix pays exactly `v`.
    fn is_equilibrium(m: &[Vec<f32>], x: &[f32], y: &[f32], v: f32) -> bool {
        let columns =
            (0..y.len()).all(|b| x.iter().zip(m).map(|(xa, row)| xa * row[b]).sum::<f32>() == v);
        let rows = m.iter().all(|row| y.iter().zip(row).map(|(yb, p)| yb * p).sum::<f32>() == v);
        columns && rows
    }

    #[test]
    fn minimax_is_worth_a_quarter_by_b() {
        assert_eq!(negamax(MINIMAX, 0), 0.25);
        let replies: Vec<f32> = [1, 2, 3].map(|s| negamax(MINIMAX, s)).to_vec();
        assert_eq!(replies, [-1.0, 0.25, -0.25], "the second player's best answers to A, B and C");
    }

    #[test]
    fn pennies_and_biased_rps_are_worth_0_at_their_mixes() {
        assert_eq!(matrix(PENNIES, 0), [[1.0, -1.0], [-1.0, 1.0]]);
        assert!(is_equilibrium(&matrix(PENNIES, 0), &[0.5, 0.5], &[0.5, 0.5], 0.0));
        let rps = matrix(BIASED_RPS, 0);
        assert_eq!(rps, [[0.0, -0.5, 1.0], [0.5, 0.0, -0.5], [-1.0, 0.5, 0.0]]);
        assert!(is_equilibrium(&rps, &[0.25, 0.5, 0.25], &[0.25, 0.5, 0.25], 0.0));
        assert!(
            !is_equilibrium(&rps, &[1.0 / 3.0; 3], &[1.0 / 3.0; 3], 0.0),
            "the uniform mix is not"
        );
    }

    #[test]
    fn move_then_joint_is_worth_0_by_r() {
        // L: the first row dominates the second, and the second player's best reply to it takes −½.
        let l = matrix(MOVE_THEN_JOINT, 1);
        assert_eq!(l, [[-0.5, 1.0], [-0.75, 0.75]]);
        assert!(l[0].iter().zip(&l[1]).all(|(top, bottom)| top > bottom));
        assert_eq!(l[0].iter().copied().fold(f32::INFINITY, f32::min), -0.5);
        // M: the second player alone picks, between ¼ and −¼.
        assert_eq!(matrix(MOVE_THEN_JOINT, 2), [[0.25, -0.25]]);
        // R: matching pennies for ½.
        assert!(is_equilibrium(&matrix(MOVE_THEN_JOINT, 3), &[0.5, 0.5], &[0.5, 0.5], 0.0));
        // So the first player's actions are worth −½, −¼ and 0, and R is best; yet L's payoffs have the
        // highest mean.
        let joint: [f32; 3] = [-0.5, -0.25, 0.0];
        let best = (0..3).max_by(|&a, &b| joint[a].total_cmp(&joint[b]));
        assert_eq!(best, Some(2));
        let mean = |s: u16| {
            let m = matrix(MOVE_THEN_JOINT, s);
            let cells: Vec<f32> = m.concat();
            cells.iter().sum::<f32>() / f32::from(u8::try_from(cells.len()).unwrap())
        };
        assert_eq!([1, 2, 3].map(mean), [0.125, 0.0, 0.0]);
    }

    #[test]
    fn spots_follow_their_tables() {
        assert_eq!(MINIMAX.node(&0), Node::Move(Player::First));
        assert_eq!(MINIMAX.node(&3), Node::Move(Player::Second));
        assert_eq!(MINIMAX.node(&9), Node::Over(-0.25));
        assert_eq!(PENNIES.node(&0), Node::Joint([2, 2]));
        assert_eq!(MOVE_THEN_JOINT.node(&2), Node::Joint([1, 2]));
        let mut actions = vec![7];
        MINIMAX.actions(&3, &mut actions);
        assert_eq!(actions, [0, 1, 2]);
        MINIMAX.actions(&9, &mut actions);
        assert!(actions.is_empty(), "no actions at a finished spot");
        PENNIES.actions(&0, &mut actions);
        assert!(actions.is_empty(), "no actions at a joint spot");
        assert_eq!(MINIMAX.play(&0, 1), Some(2));
        assert_eq!(BIASED_RPS.play_joint(&0, [2, 1]), Some(4), "scissors against paper");
    }

    #[test]
    fn what_a_spot_does_not_offer_is_refused() {
        assert_eq!(MINIMAX.play(&0, 3), None, "only three actions");
        assert_eq!(MINIMAX.play(&4, 0), None, "a finished spot");
        assert_eq!(MINIMAX.play_joint(&0, [0, 0]), None, "not a joint spot");
        assert_eq!(PENNIES.play(&0, 0), None);
        assert_eq!(PENNIES.play_joint(&0, [2, 0]), None);
        assert_eq!(PENNIES.play_joint(&0, [0, 2]), None);
        assert_eq!(PENNIES.play_joint(&0, [u32::MAX, u32::MAX]), None);
        assert_eq!(MOVE_THEN_JOINT.play_joint(&2, [1, 0]), None, "the first player has one option");
        assert_eq!(MINIMAX.node(&11), Node::Over(0.0), "an index past the table");
        assert_eq!(MINIMAX.play(&11, 0), None);
        let short = Explicit(&[Spot::Move(Player::First, &[5])]);
        assert_eq!(short.play(&0, 0), Some(5));
        assert_eq!(short.node(&5), Node::Over(0.0), "a child past the table");
    }
}
