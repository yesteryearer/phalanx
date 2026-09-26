//! Leaf values for the search (spec 6.7): section 7's evaluation as a value between −1 and 1.

use phalanx_core::{Ruleset, State};

use crate::eval::{score, views};
use crate::game::payoff;

/// Section 7's evaluation as a value for the search, from Athens' view (design-search C5).
///
/// It takes the antisymmetric part of the two sides' scores, `(score(s, A) − score(s, S)) / 2`, which is
/// zero-sum where section 7's nearest-enemy term alone is not. It divides that by the scale and squashes
/// it with softsign, `y / (1 + |y|)`, which needs no transcendental function and so is exact on every
/// platform. A finished game is worth exactly its payoff: 1, −1, or 0 for a draw. A position whose combat
/// is pending is valued on its board alone, before that combat's damage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heuristic {
    scale: f64,
}

impl Default for Heuristic {
    /// The scale 24: a whole piece with its health scores 24, and is worth ±½.
    fn default() -> Heuristic {
        Heuristic { scale: 24.0 }
    }
}

impl Heuristic {
    /// A heuristic at `scale`, which must be positive: the score difference worth ±½.
    pub const fn new(scale: f64) -> Heuristic {
        Heuristic { scale }
    }

    /// The value of `s` to Athens, between −1 and 1.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a value in (−1, 1) rounds to the nearest f32"
    )]
    pub fn value(&self, rules: &Ruleset, s: &State) -> f32 {
        if let Some(outcome) = s.outcome() {
            return payoff(outcome);
        }
        let [athens, sparta] = views(rules, s);
        let difference = score(&athens) - score(&sparta);
        let y = difference / 2.0 / self.scale;
        (y / (1.0 + y.abs())) as f32
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "the values are pinned exactly (spec 11.1)")]
mod tests {
    use super::Heuristic;
    use phalanx_core::{Ruleset, State};

    fn value(ppn: &str) -> f32 {
        let rules = Ruleset::default();
        let s: State = rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"));
        Heuristic::default().value(&rules, &s)
    }

    #[test]
    fn values() {
        let rules = Ruleset::default();
        assert_eq!(Heuristic::default().value(&rules, &rules.initial()), 0.0, "the start is even");
        // (−25.4 − 22.9) / 2 = −24.15, over 24 is −1.00625, and softsign gives −0.5015576…
        assert_eq!(
            value(
                "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3"
            ),
            -0.501_557_65
        );
        // (38.1 + 43.2) / 2 = 40.65, over 24 is 1.69375.
        assert_eq!(value("A M 1 0-0 AHe5NE4 AHf5NW4 SHe9S4"), 0.628_770_3);
    }

    #[test]
    fn finished_games_are_worth_their_payoff() {
        assert_eq!(value("A E 7 0-0 AHe6S4 = A annihilation"), 1.0);
        assert_eq!(value("A E 21 5-0 AHa2N4 AHe5N4 SHh8S4 SHi8SW4 = A centre"), 1.0);
        assert_eq!(value("S E 120 1-1 AHa2N4 SHi9SW4 = D round-limit"), 0.0);
        assert_eq!(value("S E 8 0-0 SHe6S4 = S annihilation"), -1.0);
    }

    #[test]
    fn the_scale_sets_what_is_worth_a_half() {
        let rules = Ruleset::default();
        let s: State =
            rules.parse("A M 1 0-0 AHe5NE4 AHf5NW4 SHe9S4").unwrap_or_else(|e| panic!("{e:?}"));
        // At scale 40.65 the difference is exactly the scale: softsign(1) = ½.
        assert_eq!(Heuristic::new(40.65).value(&rules, &s), 0.5);
    }
}
