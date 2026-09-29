//! Diogenes v0.1 (spec 6.8, design-diogenes 3.3): the first search player, Monte Carlo tree search with
//! the heuristic leaf value, no network and no priors. And Diogenes v0.2 (design-v3-diogenes-v0.2), who
//! never leaves free damage on the table at a pick.

use phalanx_core::{Action, Assignment, Phase, Ruleset, Side, State};
use phalanx_search::{
    Game, Node, Player as Seat, Root, Search, Settings, SplitMix64, draw, purify,
};

use crate::game::Phalanx;
use crate::player::Player;
use crate::value::Heuristic;

/// Options under this share of Diogenes' average mix are dropped before it draws its own pick
/// (design-diogenes M2).
pub const PURIFY: f64 = 0.05;

/// Diogenes (spec 6.8): v0.1, or v0.2.
///
/// It searches every decision afresh, valuing new positions with the heuristic, and plays the most
/// visited move. At a joint pick it plays the most visited option where only its side chooses. Where both
/// sides choose, it draws from its average mix after dropping options under 5%. Its generator is seeded
/// once and every decision continues it, so a seed gives one game.
///
/// v0.2 searches the game with the free-damage filter ([`Phalanx::with_free_damage`]), which has the last
/// word on every pick he settles, in his tree and his own (design-v3-diogenes-v0.2 D1, D2). It never
/// touches a move.
pub struct Diogenes {
    game: Phalanx,
    heuristic: Heuristic,
    search: Search<Phalanx>,
    rng: SplitMix64,
    /// A scratch mix, kept so that a decision allocates nothing once it has grown.
    mix: Vec<f64>,
}

impl Diogenes {
    /// Diogenes v0.1 under `rules`, seeded with `seed`, searching with `settings`.
    pub fn new(rules: Ruleset, seed: u64, settings: Settings) -> Diogenes {
        Diogenes::playing(Phalanx::new(rules), seed, settings)
    }

    /// Diogenes v0.2 under `rules`, seeded with `seed`, searching with `settings`: v0.1 with the
    /// free-damage filter on every pick (design-v3-diogenes-v0.2 D4).
    pub fn v0_2(rules: Ruleset, seed: u64, settings: Settings) -> Diogenes {
        Diogenes::playing(Phalanx::with_free_damage(rules), seed, settings)
    }

    fn playing(game: Phalanx, seed: u64, settings: Settings) -> Diogenes {
        Diogenes {
            game,
            heuristic: Heuristic::default(),
            search: Search::new(settings),
            rng: SplitMix64::new(seed),
            mix: Vec::new(),
        }
    }

    /// The search behind its last decision.
    pub const fn search(&self) -> &Search<Phalanx> {
        &self.search
    }

    /// The game it searches: the plain one for v0.1, the one with the free-damage filter for v0.2.
    pub const fn game(&self) -> &Phalanx {
        &self.game
    }

    /// `side`'s option at the joint pick `s`: `None` when the side has no choice there, or when the
    /// search stopped.
    fn option(&mut self, s: &State, side: Side) -> Option<u32> {
        let Node::Joint(counts) = self.game.node(s) else { return None };
        let seat = if side == Side::Athens { Seat::First } else { Seat::Second };
        if counts[seat.index()] < 2 {
            return None;
        }
        self.search.run(&self.game, s, &mut self.heuristic, &mut self.rng).ok()?;
        let chosen = match self.search.root()? {
            Root::Pick(_) => self.search.best()?,
            Root::Pair(_) => {
                self.search.mix(seat, &mut self.mix);
                purify(&mut self.mix, PURIFY);
                u32::try_from(draw(&self.mix, self.rng.next_f64())).ok()?
            }
            Root::Over(_) | Root::Move(_) => return None,
        };
        // v0.2's filter has the last word on his own pick too; v0.1's game has none.
        Some(self.game.filter_pick(s, seat, chosen))
    }
}

impl Player for Diogenes {
    fn choose_action(&mut self, s: &State) -> Option<Action> {
        if s.phase() != Phase::Move {
            return None;
        }
        self.search.run(&self.game, s, &mut self.heuristic, &mut self.rng).ok()?;
        self.search.action(self.search.best()?)
    }

    fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment {
        self.option(s, side)
            .and_then(|option| self.game.assignment(s, side, option))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::Diogenes;
    use crate::game::Phalanx;
    use phalanx_core::Ruleset;
    use phalanx_search::Settings;

    #[test]
    fn each_version_searches_its_own_game() {
        let (rules, settings) = (Ruleset::default(), Settings::default());
        assert_eq!(Diogenes::new(rules.clone(), 1, settings).game(), &Phalanx::new(rules.clone()));
        let v0_2 = Diogenes::v0_2(rules.clone(), 1, settings);
        assert_eq!(v0_2.game(), &Phalanx::with_free_damage(rules));
    }
}
