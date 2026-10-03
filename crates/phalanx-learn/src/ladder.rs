//! The Diogenes ladder (design-achilles-v0.1 5.4, N16): Achilles, his network asked through a batcher,
//! against Diogenes at each of a ladder of simulation budgets, in seeded pairs through the arena. The
//! scores along the ladder place Achilles where he plays level with Diogenes.

use std::thread::{self, JoinHandle};

use phalanx_ai::{Achilles, Arena, ArenaError, Diogenes, Player, Report};
use phalanx_core::{Ruleset, State};
use phalanx_search::Settings;

use crate::book::position_after;
use crate::net::{Batcher, NetEvaluator};
use crate::record::Decision;

/// A ladder's settings (design-achilles-v0.1 5.4).
#[derive(Clone, Debug, PartialEq)]
pub struct LadderConfig {
    /// The rules.
    pub rules: Ruleset,
    /// Achilles' search: 800 simulations, no noise, the most visited move.
    pub achilles: Settings,
    /// Whether his network's inputs have the extras.
    pub extras: bool,
    /// Diogenes' budgets, one rung each, in order: 1,000, 3,000, 10,000, 30,000, 100,000 and 300,000.
    pub rungs: Vec<u32>,
    /// Pairs of games at each rung, each pair once from each side.
    pub pairs: u32,
    /// The matches' seed, the same at every rung.
    pub seed: u64,
    /// Games played at once.
    pub threads: usize,
    /// A book of openings (design-gumbel 9): each rung plays `pairs` pairs from each, opening i seeded
    /// with `seed + i`; empty, every pair starts from the ruleset's start.
    pub book: Vec<Vec<Decision>>,
}

impl LadderConfig {
    /// The ladder's rungs (design-achilles-v0.1 5.4): Diogenes at 1,000 to 300,000 simulations.
    pub const RUNGS: [u32; 6] = [1_000, 3_000, 10_000, 30_000, 100_000, 300_000];
}

/// One rung's match: Diogenes' budget, and the games, Achilles as X.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rung {
    /// Diogenes' simulations.
    pub simulations: u32,
    /// Every game of the match.
    pub report: Report,
}

/// Why a ladder stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LadderError {
    /// A match went wrong at this rung: when the network stops answering, Achilles owes an action he
    /// cannot give.
    Arena(u32, ArenaError),
    /// The ladder's thread stopped before finishing.
    Worker,
    /// The book's opening of this number does not reach a position a game can start from.
    Book(u32),
}

/// A ladder being climbed, on its own thread, while the driver serves Achilles' network.
pub struct Ladder {
    batcher: Batcher,
    climber: Option<JoinHandle<Result<Vec<Rung>, LadderError>>>,
}

impl Ladder {
    /// Starts the ladder: each rung's match in turn, Achilles as X from the same seed.
    pub fn start(config: LadderConfig) -> Ladder {
        let batcher = Batcher::new();
        let asking = batcher.clone();
        let climber = thread::spawn(move || {
            let climbed = climb(&config, &asking);
            asking.close();
            climbed
        });
        Ladder { batcher, climber: Some(climber) }
    }

    /// The batcher Achilles asks through, for the driver to serve.
    pub const fn batcher(&self) -> &Batcher {
        &self.batcher
    }

    /// Stops the ladder: the games in progress fail, and no more are played.
    pub fn stop(&self) {
        self.batcher.stop();
    }

    /// Waits for the ladder to end, and returns each rung's match. The driver must go on serving the
    /// batcher until it is done, or stop it, or this waits for ever.
    ///
    /// # Errors
    /// A match that went wrong, as when the ladder was stopped, or a thread that stopped early.
    pub fn finish(mut self) -> Result<Vec<Rung>, LadderError> {
        match self.climber.take().map(JoinHandle::join) {
            Some(Ok(climbed)) => climbed,
            _ => Err(LadderError::Worker),
        }
    }
}

impl Drop for Ladder {
    fn drop(&mut self) {
        if let Some(climber) = self.climber.take() {
            self.batcher.stop();
            let _ = climber.join();
        }
    }
}

/// The positions the rungs' pairs start from, with the number each takes as its seed's offset: the
/// ruleset's start alone without a book, else the book's openings in order.
fn starts(config: &LadderConfig) -> Result<Vec<(u64, Option<State>)>, LadderError> {
    if config.book.is_empty() {
        return Ok(vec![(0, None)]);
    }
    config
        .book
        .iter()
        .enumerate()
        .map(|(i, opening)| {
            let number = u32::try_from(i).unwrap_or(u32::MAX);
            let s =
                position_after(&config.rules, opening).map_err(|_| LadderError::Book(number))?;
            if !crate::book::awaits_move(&s) {
                return Err(LadderError::Book(number));
            }
            Ok((u64::from(number), Some(s)))
        })
        .collect()
}

/// Every rung's match, in order: from each start, `pairs` pairs.
fn climb(config: &LadderConfig, batcher: &Batcher) -> Result<Vec<Rung>, LadderError> {
    let starts = starts(config)?;
    let mut rungs = Vec::with_capacity(config.rungs.len());
    for &simulations in &config.rungs {
        let mut games = Vec::new();
        for (offset, start) in &starts {
            let arena = Arena {
                rules: config.rules.clone(),
                start: *start,
                pairs: config.pairs,
                seed: config.seed.wrapping_add(*offset),
                threads: config.threads,
                records: false,
                names: ["achilles".into(), format!("diogenes:sims={simulations}")],
            };
            let achilles = |seed| {
                let net = NetEvaluator::new(batcher.join(), config.extras);
                Box::new(Achilles::guided_by(config.rules.clone(), seed, config.achilles, net))
                    as Box<dyn Player>
            };
            let diogenes = |seed| {
                let settings = Settings { simulations, ..Settings::default() };
                Box::new(Diogenes::new(config.rules.clone(), seed, settings)) as Box<dyn Player>
            };
            let report =
                arena.run(&achilles, &diogenes).map_err(|e| LadderError::Arena(simulations, e))?;
            games.extend(report.games);
        }
        rungs.push(Rung { simulations, report: Report { games } });
    }
    Ok(rungs)
}
