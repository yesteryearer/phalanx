//! The one-move player (spec 7).

use phalanx_core::{Action, Assignment, Phase, Ruleset, Side, State};
use phalanx_search::SplitMix64;

use crate::eval::evaluate;
use crate::player::Player;
use crate::stand_in::stand_in;

/// How many of the best actions the softmax chooses among (spec 7).
const TOP: usize = 8;

/// The one-move player (spec 7). It scores each legal action by the position after its combat, with
/// both sides' picks by the stand-in rule, orders them by score and then by perspective index, and picks
/// among the eight best by softmax. Its own picks are the stand-in's.
#[derive(Clone, Debug)]
pub struct OneMove {
    rules: Ruleset,
    rng: SplitMix64,
    temperature: f64,
    /// Each action with its score and perspective index, kept so that a decision allocates only once.
    scored: Vec<(f64, u16, Action)>,
}

impl OneMove {
    /// A one-move player seeded with `seed`, at `temperature`: 1.5 in spec 7, or 0 to always take the
    /// best.
    pub fn new(rules: Ruleset, seed: u64, temperature: f64) -> OneMove {
        OneMove { rules, rng: SplitMix64::new(seed), temperature, scored: Vec::new() }
    }
}

impl Player for OneMove {
    fn choose_action(&mut self, s: &State) -> Option<Action> {
        if s.phase() != Phase::Move {
            return None;
        }
        let (rules, mover) = (&self.rules, s.to_act());
        self.scored.clear();
        for action in rules.legal_actions(s) {
            let Ok(combat) = rules.apply_action(s, action) else { continue };
            let athens = stand_in(rules, &combat, Side::Athens);
            let sparta = stand_in(rules, &combat, Side::Sparta);
            let Ok((next, _)) = rules.resolve_combat(&combat, &athens, &sparta) else { continue };
            let index = action.perspective_index(rules.board(), mover);
            self.scored.push((evaluate(rules, &next, mover), index, action));
        }
        // Highest score first, then lowest perspective index: a total order, so the same on every
        // platform and symmetric between the sides.
        self.scored.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let u = if self.temperature > 0.0 { self.rng.next_f64() } else { 0.0 };
        let mut top = [0.0; TOP];
        for (slot, (score, _, _)) in top.iter_mut().zip(&self.scored) {
            *slot = *score;
        }
        let best = pick(&top[..self.scored.len().min(TOP)], u, self.temperature);
        self.scored.get(best).map(|&(_, _, action)| action)
    }

    fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment {
        stand_in(&self.rules, s, side)
    }
}

/// The softmax pick (spec 7), over scores given highest first. At temperature 0 it is the first.
/// Otherwise each of the first eight weighs `exp((v − v₀) / temperature)`, and the pick is the first
/// index at which `u` times the total weight, less the running weights, reaches 0; when rounding leaves
/// `u` past the last weight, the pick is the last of the eight. `exp` comes from `libm`, so the pick is
/// the same on every platform.
pub fn pick(scores: &[f64], u: f64, temperature: f64) -> usize {
    let top = &scores[..scores.len().min(TOP)];
    let (Some(&best), true) = (top.first(), temperature > 0.0) else { return 0 };
    let weight = |v: f64| libm::exp((v - best) / temperature);
    let total: f64 = top.iter().map(|&v| weight(v)).sum();
    let mut x = u * total;
    for (i, &v) in top.iter().enumerate() {
        x -= weight(v);
        if x <= 0.0 {
            return i;
        }
    }
    top.len() - 1
}

#[cfg(test)]
mod tests {
    use super::{OneMove, pick};
    use crate::player::Player;
    use phalanx_core::{Action, Ruleset, State};

    #[test]
    fn softmax_over_the_top_eight() {
        // Weights 1, e^−1 and e^−2 at temperature 1.5.
        let scores = [3.0, 1.5, 0.0];
        assert_eq!([0.5, 0.7, 0.95].map(|u| pick(&scores, u, 1.5)), [0, 1, 2]);
        assert_eq!(pick(&[1.0; 10], 0.999, 1.5), 7, "only the first eight are weighed");
        assert_eq!(pick(&scores, 0.99, 0.0), 0, "temperature 0 takes the best");
        assert_eq!(pick(&[], 0.5, 1.5), 0);
        assert_eq!(
            pick(&scores, 1.5, 1.5),
            2,
            "a draw past every weight takes the last of the eight"
        );
    }

    /// The one-move player's action in a position, in notation.
    fn chooses(ppn: &str, seed: u64, temperature: f64) -> String {
        let rules = Ruleset::default();
        let s: State = rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"));
        let action: Action =
            OneMove::new(rules.clone(), seed, temperature).choose_action(&s).expect("an action");
        rules.show(&action).to_string()
    }

    #[test]
    fn at_temperature_0_it_takes_the_best_and_the_lowest_index_among_equals() {
        // Three actions kill e5 through its rear for the win at turn 7, all scoring 999 993: e6:SE, e6:S
        // and e6-f6:S. e6:SE has the lowest index.
        assert_eq!(chooses("A M 7 0-0 AHe6N4 SHe5S2", 1, 0.0), "e6:SE");
    }

    #[test]
    fn at_temperature_1_5_it_draws_among_the_top_eight() {
        // Athens scores its fifth point at turn 21 whatever Sparta does, so every action scores −999 979.
        // In Sparta's perspective i8 is a2 facing N, and h8 is b2. The top eight are a2's five turns and
        // its first three steps. Seed 12345's first draw, 0.1330796686614273, over eight equal weights
        // takes the second: perspective a2:SE, which is i8:NW.
        assert_eq!(chooses("S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4", 12_345, 1.5), "i8:NW");
        assert_eq!(chooses("S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4", 12_345, 0.0), "i8:SW");
    }

    #[test]
    fn nothing_to_choose_outside_the_move_phase() {
        let rules = Ruleset::default();
        let combat: State =
            rules.parse("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1").unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(OneMove::new(rules, 1, 1.5).choose_action(&combat), None);
    }
}
