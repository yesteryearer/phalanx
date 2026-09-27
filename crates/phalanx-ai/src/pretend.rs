//! The pretend network (spec 6.9, design-achilles 2.1). It stands in for Achilles' network until one is
//! trained, and it is only for testing: a trained network replaces it (the owner's call, 2026-09-27).

use phalanx_core::{Action, State};
use phalanx_search::{Choices, Evaluator, Game, Player};

use crate::game::Phalanx;
use crate::value::Heuristic;

/// The pretend network (spec 6.9): Diogenes' leaf value as its value, and that leaf value one step ahead,
/// sharpened by a softmax, as its priors.
///
/// Its value is the heuristic's, as the search's evaluator gives it: a pending combat is resolved first
/// with the stand-in picks. For its priors, it takes the position each option reaches, and that position's
/// value to the chooser, v; the option then weighs `exp((v − v_best) / temperature)`, with `libm`'s `exp`,
/// so the weights are the same on every platform. The options that look best one step ahead get most of
/// the weight, and none gets none. An option the game refuses weighs NaN, which the search rejects.
#[derive(Clone, Debug)]
pub struct PretendNet {
    heuristic: Heuristic,
    temperature: f64,
    /// Each option's value to the chooser, kept so that a call allocates nothing once it has grown.
    values: Vec<f64>,
}

impl PretendNet {
    /// Its temperature (design-achilles M6): an option a tenth of a point better weighs e times more.
    pub const TEMPERATURE: f64 = 0.1;

    /// A pretend network at `temperature`, which must be positive.
    pub fn new(temperature: f64) -> PretendNet {
        PretendNet { heuristic: Heuristic::default(), temperature, values: Vec::new() }
    }
}

impl Default for PretendNet {
    /// A pretend network at its temperature, 0.1.
    fn default() -> PretendNet {
        PretendNet::new(PretendNet::TEMPERATURE)
    }
}

impl Evaluator<Phalanx> for PretendNet {
    /// Diogenes' leaf value (design-diogenes 3.2).
    fn value(&mut self, game: &Phalanx, s: &State) -> f32 {
        Evaluator::value(&mut self.heuristic, game, s)
    }

    /// Diogenes' leaf value, and each option weighed by the leaf value it reaches (design-achilles 2.1).
    fn evaluate(
        &mut self,
        game: &Phalanx,
        s: &State,
        choices: Choices<'_, Action>,
        priors: &mut Vec<f64>,
    ) -> f32 {
        let sign = match choices.player() {
            Player::First => 1.0,
            Player::Second => -1.0,
        };
        self.values.clear();
        match choices {
            Choices::Actions(_, actions) => {
                for &a in actions {
                    let reached = game.play(s, a);
                    let value =
                        reached.map(|next| Evaluator::value(&mut self.heuristic, game, &next));
                    self.values.push(value.map_or(f64::NAN, |v| sign * f64::from(v)));
                }
            }
            Choices::Picks(player, n) => {
                for pick in 0..n {
                    let picks = if player == Player::First { [pick, 0] } else { [0, pick] };
                    let reached = game.play_joint(s, picks);
                    let value =
                        reached.map(|next| Evaluator::value(&mut self.heuristic, game, &next));
                    self.values.push(value.map_or(f64::NAN, |v| sign * f64::from(v)));
                }
            }
        }
        let best = self.values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        priors.clear();
        priors.extend(self.values.iter().map(|&v| libm::exp((v - best) / self.temperature)));
        Evaluator::value(&mut self.heuristic, game, s)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "the values are pinned exactly (spec 11.1)")]
mod tests {
    use super::PretendNet;
    use crate::game::Phalanx;
    use crate::value::Heuristic;
    use phalanx_core::{Action, State};
    use phalanx_search::{Choices, Evaluator, Game, Player};

    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    /// Where only Athens' e4 chooses: e5 (option 0) or f5 (option 1).
    const PICK: &str = "A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1";

    fn at(game: &Phalanx, ppn: &str) -> State {
        game.rules().parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"))
    }

    fn near(got: f64, want: f64) -> bool {
        (got - want).abs() < 1e-12
    }

    #[test]
    fn its_value_is_diogenes_leaf_value() {
        let game = Phalanx::default();
        let mut net = PretendNet::default();
        assert_eq!(net.value(&game, &at(&game, Q39)), -0.501_557_65);
        assert_eq!(net.value(&game, &game.rules().initial()), 0.0);
        assert_eq!(net.value(&game, &at(&game, PICK)), -0.127_272_73, "the pending combat first");
    }

    #[test]
    fn a_pick_is_weighed_by_the_value_it_reaches() {
        // Option 0 hits e5's rear for 2 and f5 lives: Athens' score is −30.1 and Sparta's 28.9, and e4
        // contests the centre, so the value is softsign(−29.5 / 24). Option 1 kills f5 (design-achilles
        // 3.3, N2).
        let game = Phalanx::default();
        let wound = at(&game, "S M 6 0-0 AHe4N4 SHe5N2 SHf5SE1");
        assert_eq!(Heuristic::default().value(game.rules(), &wound), -0.551_401_85);
        let mut net = PretendNet::default();
        let mut priors = vec![7.0];
        let value =
            net.evaluate(&game, &at(&game, PICK), Choices::Picks(Player::First, 2), &mut priors);
        assert_eq!(value, -0.127_272_73, "the position's own value");
        assert_eq!(priors.len(), 2);
        assert!(near(priors[0], 0.014_388_999_548_756_64), "{priors:?}: exp(−4.2412913 / 0.1 ...)");
        assert_eq!(priors[1], 1.0, "the kill reaches the best value");
    }

    #[test]
    fn a_move_is_weighed_by_the_value_it_reaches() {
        let game = Phalanx::default();
        let q39 = at(&game, Q39);
        let mut actions = Vec::new();
        game.actions(&q39, &mut actions);
        assert_eq!(actions.len(), 98);
        let mut heuristic = Heuristic::default();
        let values: Vec<f64> = actions
            .iter()
            .map(|&a| {
                let next = game.play(&q39, a).expect("a legal action");
                f64::from(Evaluator::value(&mut heuristic, &game, &next))
            })
            .collect();
        let best = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut priors = Vec::new();
        let mut net = PretendNet::default();
        let _ = net.evaluate(&game, &q39, Choices::Actions(Player::First, &actions), &mut priors);
        assert_eq!(priors.len(), 98);
        for (p, v) in priors.iter().zip(&values) {
            assert!(near(*p, libm::exp((v - best) / 0.1)), "{p} for {v}");
        }
        let strongest = (0..98).max_by(|&i, &j| priors[i].total_cmp(&priors[j])).expect("98 moves");
        assert_eq!(priors[strongest], 1.0);
        assert_eq!(values[strongest], best);
        let shown: Action = actions[strongest];
        assert_eq!(game.rules().show(&shown).to_string(), "g5-f5:NW", "the kill on the centre");
    }

    #[test]
    fn each_side_weighs_by_its_own_view() {
        // Sparta to move: e6:S, e6:SE and e6-f6:S strike e5's rear for 2 and win at once, worth −0.9992 to
        // Athens and so the best to Sparta. They weigh exactly 1; every other move less.
        let game = Phalanx::default();
        let s = at(&game, "S M 8 0-0 AHe5S2 SHe6N4");
        let mut actions = Vec::new();
        game.actions(&s, &mut actions);
        let mut priors = Vec::new();
        let _ = PretendNet::default().evaluate(
            &game,
            &s,
            Choices::Actions(Player::Second, &actions),
            &mut priors,
        );
        let rules = game.rules();
        for (a, p) in actions.iter().zip(&priors) {
            let shown = rules.show(a).to_string();
            if ["e6:S", "e6:SE", "e6-f6:S"].contains(&shown.as_str()) {
                assert_eq!(*p, 1.0, "{shown}");
            } else {
                assert!(*p < 1.0, "{shown}: {p}");
            }
        }
    }
}
