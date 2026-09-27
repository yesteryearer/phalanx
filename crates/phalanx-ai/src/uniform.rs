//! The uniform player (design-m2-m3 2.1): the baseline that the other players are measured against.

use phalanx_core::{Action, Assignment, Ruleset, Side, State};
use phalanx_search::SplitMix64;

use crate::player::Player;
use crate::stand_in::stand_in;

/// A player that takes each legal action with equal chance, drawing `below(count)` over the actions in
/// index order, and picks its targets by the stand-in rule.
#[derive(Clone, Debug)]
pub struct Uniform {
    rules: Ruleset,
    rng: SplitMix64,
}

impl Uniform {
    /// A uniform player seeded with `seed`.
    pub fn new(rules: Ruleset, seed: u64) -> Uniform {
        Uniform { rules, rng: SplitMix64::new(seed) }
    }
}

impl Player for Uniform {
    fn choose_action(&mut self, s: &State) -> Option<Action> {
        let count = self.rules.legal_actions(s).count();
        if count == 0 {
            return None;
        }
        let drawn = usize::try_from(self.rng.below(count as u64)).ok()?;
        self.rules.legal_actions(s).nth(drawn)
    }

    fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment {
        stand_in(&self.rules, s, side)
    }
}

#[cfg(test)]
mod tests {
    use super::Uniform;
    use crate::player::Player;
    use phalanx_core::{Ruleset, Side, State};

    #[test]
    fn seed_0_plays_action_195_of_the_start() {
        // The back row's 25 turns, a2's 30 actions and b2 to e2's 34 each come first; action 195 is
        // then f2's fifth turn.
        let rules = Ruleset::default();
        let action =
            Uniform::new(rules.clone(), 0).choose_action(&rules.initial()).expect("an action");
        assert_eq!(rules.show(&action).to_string(), "f2:NW");
    }

    #[test]
    fn nothing_to_choose_outside_the_move_phase() {
        let rules = Ruleset::default();
        let combat: State =
            rules.parse("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1").unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(Uniform::new(rules, 1).choose_action(&combat), None);
    }

    #[test]
    fn its_picks_are_the_stand_ins() {
        let rules = Ruleset::default();
        let s: State = rules
            .parse("S C 8 0-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4")
            .unwrap_or_else(|e| panic!("{e:?}"));
        let picks = Uniform::new(rules.clone(), 3).choose_assignment(&s, Side::Sparta);
        assert_eq!(rules.show(&(Side::Sparta, picks)).to_string(), "S: d7>c6 e7>e6");
    }
}
