//! Achilles (spec 6.9, design-achilles 2.2, design-achilles-v0.1 5.4): the first neural approach, Monte
//! Carlo tree search guided by a network's priors and value. Achilles v0.0, the scaffold, is guided by the
//! pretend network; from v0.1 on a trained network guides him.

use phalanx_core::{Action, Assignment, Phase, Ruleset, Side, State};
use phalanx_search::{
    Evaluator, FirstPlay, Game, Gumbel, InteriorRule, Node, Player as Seat, Root, RootRule, Search,
    Settings, SplitMix64, draw, purify,
};

use crate::diogenes::PURIFY;
use crate::game::Phalanx;
use crate::player::Player;
use crate::pretend::PretendNet;

/// Achilles (spec 6.9), guided by the network `E`: the pretend network in v0.0.
///
/// He searches every decision afresh, guided by the network's priors and valued by it, and plays the most
/// visited move. At a joint pick he plays the most visited option where only his side chooses. Where both
/// choose, he draws from his average mix after dropping options under 5%, as Diogenes does. His
/// generator is seeded once and every decision continues it, so a seed gives one game.
pub struct Achilles<E = PretendNet> {
    game: Phalanx,
    net: E,
    search: Search<Phalanx>,
    rng: SplitMix64,
    /// A scratch mix, kept so that a decision allocates nothing once it has grown.
    mix: Vec<f64>,
}

impl Achilles {
    /// Achilles v0.0's settings (spec 6.9, design-achilles A4): AlphaZero's search, with 800 simulations,
    /// `c_init` 1.25, `c_base` 19,652, and an untried option worth 0, an even result. Where both sides pick
    /// blind, Diogenes' regret matching+, with a tenth of even picks and tables of up to 64 combinations.
    /// No root noise: that is for self-play (spec 6.10).
    pub const fn settings() -> Settings {
        Settings {
            simulations: 800,
            c_init: 1.25,
            c_base: 19_652.0,
            even_share: 0.1,
            table_limit: 64,
            first_play: FirstPlay::Fixed(0.0),
            root_noise: None,
            root: RootRule::Puct,
            interior: InteriorRule::Puct,
            gumbel: Gumbel::PAPER,
        }
    }

    /// Achilles v0.0 under `rules`, seeded with `seed`, searching with `settings`, guided by the pretend
    /// network.
    pub fn new(rules: Ruleset, seed: u64, settings: Settings) -> Achilles {
        Achilles::guided_by(rules, seed, settings, PretendNet::default())
    }
}

impl<E: Evaluator<Phalanx>> Achilles<E> {
    /// Achilles under `rules`, seeded with `seed`, searching with `settings`, guided by `net`: a trained
    /// network from v0.1 on (design-achilles-v0.1 5.4).
    pub fn guided_by(rules: Ruleset, seed: u64, settings: Settings, net: E) -> Achilles<E> {
        Achilles {
            game: Phalanx::new(rules),
            net,
            search: Search::new(settings),
            rng: SplitMix64::new(seed),
            mix: Vec::new(),
        }
    }

    /// The search behind his last decision.
    pub const fn search(&self) -> &Search<Phalanx> {
        &self.search
    }

    /// The network that guides him.
    pub const fn net(&self) -> &E {
        &self.net
    }

    /// The game he searches: always the plain one, since the free-damage filter on picks is Diogenes
    /// v0.2's, never his (design-v3-diogenes-v0.2 D5).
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
        self.search.run(&self.game, s, &mut self.net, &mut self.rng).ok()?;
        match self.search.root()? {
            Root::Pick(_) => self.search.best(),
            Root::Pair(_) => {
                self.search.mix(seat, &mut self.mix);
                purify(&mut self.mix, PURIFY);
                u32::try_from(draw(&self.mix, self.rng.next_f64())).ok()
            }
            Root::Over(_) | Root::Move(_) => None,
        }
    }
}

impl<E: Evaluator<Phalanx>> Player for Achilles<E> {
    fn choose_action(&mut self, s: &State) -> Option<Action> {
        if s.phase() != Phase::Move {
            return None;
        }
        self.search.run(&self.game, s, &mut self.net, &mut self.rng).ok()?;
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
    use super::Achilles;
    use crate::game::Phalanx;
    use phalanx_core::Ruleset;

    #[test]
    fn he_searches_the_plain_game() {
        let rules = Ruleset::default();
        let achilles = Achilles::new(rules.clone(), 1, Achilles::settings());
        assert_eq!(achilles.game(), &Phalanx::new(rules));
    }
}
