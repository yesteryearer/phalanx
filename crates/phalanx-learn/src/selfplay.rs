//! Self-play (design-achilles-v0.1 3.3, 4.1): Achilles plays himself, every decision searched afresh, and
//! each full search is kept as a lesson for the network. Many games play at once, each on its own thread,
//! all asking one network through one batcher.
//!
//! Under the Gumbel root (design-gumbel 3), the option played is the search's finalist at every turn, and
//! the lesson a full search leaves is the improved policy over every option, beside the visits.
//!
//! Openings vary two ways (design-gumbel 9), both off by default: in a share of games the moves up to a
//! turn are drawn from the network's prior at a temperature, searched by nobody and kept by nobody; and a
//! share of games start after an opening drawn from a book, a sequence of decisions from the ruleset's
//! start, which the record keeps as its first decisions.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use phalanx_ai::{Phalanx, PretendNet};
use phalanx_core::{Action, Outcome, Reason, Ruleset, Side, State};
use phalanx_search::{
    Alpha, Choices, Evaluator, FirstPlay, Game, Gumbel, InteriorRule, Node, Player, Root,
    RootNoise, RootRule, Search, SearchError, Settings, SplitMix64, draw, purify,
};

use crate::net::{Batcher, NetEvaluator};
use crate::record::{Decision, GameRecord, Lesson, Sample};

/// Resignation (AlphaGo Zero): a side resigns when its search's value of the position and of its best
/// option both fall below −`threshold`, except in the share of games played out to the end, which show
/// how often resigning would have been wrong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resign {
    /// How bad both values must look to the side, from 0 to 1.
    pub threshold: f64,
    /// The share of games played out however bad they look, from 0 to 1: 10% in AlphaGo Zero.
    pub played_out: f64,
}

/// Varied openings (design-gumbel 9): in `share` of the games, every move up to turn `turns` is drawn from
/// the network's prior raised to `1 / temperature`, with no search and no lesson. A high temperature
/// approaches a uniform draw; 1 draws from the prior as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// The last turn whose move is drawn: 0 varies nothing.
    pub turns: u16,
    /// The temperature the prior is drawn at, above 0.
    pub temperature: f64,
    /// The share of games that get varied openings, from 0 to 1.
    pub share: f64,
}

/// A book of openings (design-gumbel 9): `share` of the games start after one of `openings`, drawn
/// uniformly, each a sequence of decisions from the ruleset's start that the record keeps as its own
/// first decisions, so that every game still replays from the start.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    /// The openings, each at least one decision.
    pub openings: Vec<Vec<Decision>>,
    /// The share of games that start from the book, from 0 to 1.
    pub share: f64,
}

/// Self-play's settings, every one a knob (design-achilles-v0.1 4.1).
#[derive(Clone, Debug, PartialEq)]
pub struct SelfPlayConfig {
    /// The rules.
    pub rules: Ruleset,
    /// The search's constants: its exploration, its first-play value, and its even share and table limit
    /// where both sides pick. The budget and the root noise are set for each decision.
    pub search: Settings,
    /// A full search's simulations: 800.
    pub full: u32,
    /// A quick search's simulations, under playout cap randomization (KataGo): 100.
    pub quick: u32,
    /// The chance that a move gets a full search, which alone is kept as a lesson: ¼. At 1 every move
    /// gets one, as in AlphaZero.
    pub full_share: f64,
    /// The noise mixed into a full search's root priors: a quarter, at KataGo's concentration of 10.83
    /// shared among the moves.
    pub noise: Option<RootNoise>,
    /// Whether quick searches get the noise too: not in KataGo.
    pub noise_on_quick: bool,
    /// Whether searches at picks get the noise: not by default (design-achilles-v0.1 M8).
    pub noise_on_picks: bool,
    /// Whether every pick gets a full search: yes by default, since picks are few and decide kills
    /// (design-achilles-v0.1 M8). Otherwise picks draw full or quick searches as moves do.
    pub picks_full: bool,
    /// Up to this turn, a move or a pick where one side chooses is drawn in proportion to its visits;
    /// after it, the most visited is played: 16.
    pub sample_turns: u16,
    /// Where both sides pick, each drops the options under this share of its average mix and draws from
    /// the rest, as Diogenes does: 0.05.
    pub purify: f64,
    /// Resignation: off by default.
    pub resign: Option<Resign>,
    /// Varied openings drawn from the prior (design-gumbel 9): off by default.
    pub opening: Option<Opening>,
    /// A book of openings a share of games start from (design-gumbel 9): none by default.
    pub book: Option<Book>,
}

impl SelfPlayConfig {
    /// The first run's settings (design-achilles-v0.1 4.1): AlphaZero's search, 800 simulations for a full
    /// search and 100 for a quick one, a quarter of moves searched in full, KataGo's noise on full
    /// searches of moves, every pick searched in full, moves drawn by visits for 16 turns, blind picks
    /// purified at 5%, and no resignation.
    pub fn baseline(rules: Ruleset) -> SelfPlayConfig {
        SelfPlayConfig {
            rules,
            search: Settings {
                simulations: 800,
                c_init: 1.25,
                c_base: 19_652.0,
                even_share: 0.1,
                table_limit: 64,
                first_play: FirstPlay::Fixed(0.0),
                root_noise: None,
                root: RootRule::Puct,
                interior: InteriorRule::Puct,
                gumbel: Gumbel::default(),
            },
            full: 800,
            quick: 100,
            full_share: 0.25,
            noise: Some(RootNoise { weight: 0.25, alpha: Alpha::PerOption(10.83) }),
            noise_on_quick: false,
            noise_on_picks: false,
            picks_full: true,
            sample_turns: 16,
            purify: 0.05,
            resign: None,
            opening: None,
            book: None,
        }
    }

    /// Whether the Gumbel root rule is on (design-gumbel 3): the lessons are then the improved policy,
    /// the option played is the finalist at every turn, and the root noise and `sample_turns` are not
    /// used.
    pub fn gumbel(&self) -> bool {
        self.search.root == RootRule::Gumbel
    }

    /// Checks that the settings can play.
    ///
    /// # Errors
    /// Why they cannot: a search needs simulations, shares lie from 0 to 1, a network must guide the
    /// search, noise and resignation must be what they say, the Gumbel root takes no noise, and the
    /// Gumbel constants must be constants.
    pub fn check(&self) -> Result<(), &'static str> {
        let share = |x: f64| (0.0..=1.0).contains(&x);
        if self.full == 0 || self.quick == 0 {
            return Err("a search needs at least one simulation");
        }
        if self.gumbel() && self.noise.is_some() {
            return Err("the Gumbel root takes no root noise: its own draws are the exploration");
        }
        if (self.gumbel() || self.search.interior == InteriorRule::Gumbel)
            && !self.search.gumbel.is_valid()
        {
            return Err(
                "the Gumbel constants are at least one candidate, a c_visit of 0 or more and a c_scale above 0",
            );
        }
        if !share(self.full_share) || !share(self.purify) || !share(self.search.even_share) {
            return Err("a share lies from 0 to 1");
        }
        if matches!(self.search.first_play, FirstPlay::Untried) {
            return Err("self-play searches with a network's priors: a first-play value");
        }
        if self.noise.is_some_and(|n| n.concentration(1).is_none()) {
            return Err("the noise's weight lies from 0 to 1 and its concentration above 0");
        }
        if self.resign.is_some_and(|r| !share(r.threshold) || !share(r.played_out)) {
            return Err("resignation's threshold and share lie from 0 to 1");
        }
        if self
            .opening
            .is_some_and(|o| !share(o.share) || !o.temperature.is_finite() || o.temperature <= 0.0)
        {
            return Err("an opening's share lies from 0 to 1 and its temperature above 0");
        }
        if let Some(book) = &self.book
            && (!share(book.share)
                || book.openings.is_empty()
                || book.openings.iter().any(Vec::is_empty))
        {
            return Err(
                "a book holds at least one opening of at least one decision, and its share lies from 0 to 1",
            );
        }
        Ok(())
    }

    /// The search's settings for a decision: `simulations`, and the noise if `noisy`, never under the
    /// Gumbel root.
    fn settings(&self, simulations: u32, noisy: bool) -> Settings {
        let root_noise = self.noise.filter(|_| noisy && !self.gumbel());
        Settings { simulations, root_noise, ..self.search }
    }
}

/// Why a self-play game stopped before its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfPlayError {
    /// The network stopped answering: the batcher was stopped.
    Stopped,
    /// The search stopped: the network's priors were not probabilities, for one.
    Search(SearchError),
    /// The search gave no option to play, or the game refused the one it gave.
    Broken,
}

/// An evaluator for self-play, which may fail when its network stops answering.
pub trait Judge: Evaluator<Phalanx> {
    /// Whether the evaluator has failed, so that the searches since are not the network's.
    fn failed(&self) -> bool {
        false
    }
}

impl Judge for NetEvaluator {
    fn failed(&self) -> bool {
        NetEvaluator::failed(self)
    }
}

impl Judge for PretendNet {}

/// The option to play where one side chooses at the root: drawn in proportion to its visits while
/// `sampling`, and otherwise the most visited.
fn chosen(
    search: &Search<Phalanx>,
    options: u32,
    sampling: bool,
    rng: &mut SplitMix64,
) -> Option<u32> {
    if sampling {
        let visits: Vec<f64> = (0..options).map(|o| f64::from(search.visits(o))).collect();
        if visits.iter().sum::<f64>() > 0.0 {
            return u32::try_from(draw(&visits, rng.next_f64())).ok();
        }
    }
    search.best()
}

/// Whether the side choosing at the root would resign: its value of the root and of its best option
/// both below −`threshold`.
fn resigns(search: &Search<Phalanx>, player: Player, threshold: f64) -> bool {
    let sign = match player {
        Player::First => 1.0,
        Player::Second => -1.0,
    };
    let root = sign * f64::from(search.value());
    let best = search.best().and_then(|o| search.child_value(o)).map(|v| sign * f64::from(v));
    root < -threshold && best.is_some_and(|v| v < -threshold)
}

/// A probability of the improved policy as the records keep it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a probability in [0, 1] rounds to the nearest f32"
)]
fn narrow(p: f64) -> f32 {
    p as f32
}

/// The side a search's player is.
const fn side_of(player: Player) -> Side {
    match player {
        Player::First => Side::Athens,
        Player::Second => Side::Sparta,
    }
}

/// One game's search, generator and scratch space.
struct Table<'a, E> {
    config: &'a SelfPlayConfig,
    eval: &'a mut E,
    game: Phalanx,
    search: Search<Phalanx>,
    rng: SplitMix64,
    actions: Vec<Action>,
    mix: Vec<f64>,
}

/// What a move's search decided.
enum Moved {
    /// Play this action, and keep this lesson if the search was full.
    Play(Action, Option<Sample>),
    /// The side resigns, keeping this lesson if the search was full.
    Resign(Side, Option<Sample>),
}

impl<E: Judge> Table<'_, E> {
    /// Searches `s` with `simulations`, with the root noise if `noisy`.
    fn searched(&mut self, s: &State, simulations: u32, noisy: bool) -> Result<(), SelfPlayError> {
        self.search.set_settings(self.config.settings(simulations, noisy));
        let ran = self.search.run(&self.game, s, &mut *self.eval, &mut self.rng);
        // A network that stopped answering gives priors the search refuses: the stop comes first.
        if self.eval.failed() {
            return Err(SelfPlayError::Stopped);
        }
        ran.map_err(SelfPlayError::Search)
    }

    /// The move at `s`, where `player` moves: a full search with chance `full_share`, the action drawn by
    /// visits while `sampling`, and resignation's check.
    fn moved(
        &mut self,
        s: &State,
        player: Player,
        ply: u32,
        sampling: bool,
        played_out: bool,
    ) -> Result<Moved, SelfPlayError> {
        let config = self.config;
        let full = self.rng.next_f64() < config.full_share;
        let (simulations, noisy) =
            if full { (config.full, true) } else { (config.quick, config.noise_on_quick) };
        self.searched(s, simulations, noisy)?;
        self.game.actions(s, &mut self.actions);
        let options = u32::try_from(self.actions.len()).map_err(|_| SelfPlayError::Broken)?;
        // Under the Gumbel root the finalist is played at every turn (design-gumbel M6).
        let option = if config.gumbel() {
            self.search.best()
        } else {
            chosen(&self.search, options, sampling, &mut self.rng)
        }
        .ok_or(SelfPlayError::Broken)?;
        let action = self.search.action(option).ok_or(SelfPlayError::Broken)?;
        let sample = full.then(|| {
            let lesson = if config.gumbel() {
                self.search.target(&mut self.mix);
                Lesson::Improved(
                    (0u32..)
                        .zip(&self.actions)
                        .zip(&self.mix)
                        .map(|((o, &a), &p)| (a, self.search.visits(o), narrow(p)))
                        .collect(),
                )
            } else {
                Lesson::Move(
                    (0u32..).zip(&self.actions).map(|(o, &a)| (a, self.search.visits(o))).collect(),
                )
            };
            Sample { ply, value: self.search.value(), lesson }
        });
        let resigning =
            config.resign.is_some_and(|resign| resigns(&self.search, player, resign.threshold));
        if resigning && !played_out {
            return Ok(Moved::Resign(side_of(player), sample));
        }
        Ok(Moved::Play(action, sample))
    }

    /// A varied opening's move at `s`, where `player` moves (design-gumbel 9): drawn from the network's
    /// prior raised to `1 / temperature`, with no search. Even chances where the prior gives none.
    fn opened(
        &mut self,
        s: &State,
        player: Player,
        temperature: f64,
    ) -> Result<Action, SelfPlayError> {
        self.game.actions(s, &mut self.actions);
        if self.actions.is_empty() {
            return Err(SelfPlayError::Broken);
        }
        let choices = Choices::Actions(player, &self.actions);
        let _ = self.eval.evaluate(&self.game, s, choices, &mut self.mix);
        if self.eval.failed() {
            return Err(SelfPlayError::Stopped);
        }
        if self.mix.len() != self.actions.len() {
            return Err(SelfPlayError::Broken);
        }
        let power = 1.0 / temperature;
        for w in &mut self.mix {
            *w = if w.is_finite() && *w > 0.0 { w.powf(power) } else { 0.0 };
        }
        if self.mix.iter().sum::<f64>() <= 0.0 {
            self.mix.fill(1.0);
        }
        let drawn = draw(&self.mix, self.rng.next_f64());
        self.actions.get(drawn).copied().ok_or(SelfPlayError::Broken)
    }

    /// The picks at the joint pick `s`: a full search unless picks draw them as moves do, one side's
    /// option drawn by visits while `sampling`, or both sides' drawn from their purified average mixes.
    fn picked(
        &mut self,
        s: &State,
        ply: u32,
        sampling: bool,
    ) -> Result<([u32; 2], Option<Sample>), SelfPlayError> {
        let config = self.config;
        let full = config.picks_full || self.rng.next_f64() < config.full_share;
        let (simulations, noisy) = if full {
            (config.full, config.noise_on_picks)
        } else {
            (config.quick, config.noise_on_picks && config.noise_on_quick)
        };
        self.searched(s, simulations, noisy)?;
        let (picks, lesson) = match self.search.root() {
            Some(Root::Pick(player)) => {
                let Node::Joint(counts) = self.game.node(s) else {
                    return Err(SelfPlayError::Broken);
                };
                let n = counts[player.index()];
                let option = if config.gumbel() {
                    self.search.best()
                } else {
                    chosen(&self.search, n, sampling, &mut self.rng)
                }
                .ok_or(SelfPlayError::Broken)?;
                let visits: Vec<u32> = (0..n).map(|o| self.search.visits(o)).collect();
                let picks = match player {
                    Player::First => [option, 0],
                    Player::Second => [0, option],
                };
                let lesson = if config.gumbel() {
                    self.search.target(&mut self.mix);
                    let target = self.mix.iter().map(|&p| narrow(p)).collect();
                    Lesson::PickImproved { side: side_of(player), visits, target }
                } else {
                    Lesson::Pick { side: side_of(player), visits }
                };
                (picks, lesson)
            }
            Some(Root::Pair(_)) => {
                let mut picks = [0; 2];
                let mut mixes = [Vec::new(), Vec::new()];
                for (player, (pick, kept)) in
                    Player::BOTH.into_iter().zip(picks.iter_mut().zip(&mut mixes))
                {
                    self.search.mix(player, &mut self.mix);
                    kept.clone_from(&self.mix);
                    purify(&mut self.mix, config.purify);
                    let drawn = draw(&self.mix, self.rng.next_f64());
                    *pick = u32::try_from(drawn).map_err(|_| SelfPlayError::Broken)?;
                }
                (picks, Lesson::Blind(mixes))
            }
            _ => return Err(SelfPlayError::Broken),
        };
        let sample = full.then(|| Sample { ply, value: self.search.value(), lesson });
        Ok((picks, sample))
    }
}

/// Plays one self-play game from the start under `config`, judging positions with `eval` and drawing
/// every chance from a generator seeded with `seed` (design-achilles-v0.1 3.3).
///
/// Each move draws a full search with chance `full_share`, and each pick one too unless `picks_full`; a
/// full search's root takes the noise, and its result is kept as a lesson. Up to `sample_turns`, a move
/// or a one-sided pick is drawn by its visits; after that the most visited is played. Where both sides
/// pick, each purifies its average mix and draws from it. With resignation on, a move's search may end
/// the game, unless the game was drawn at its start to be played out. Under the Gumbel root
/// (design-gumbel 3) there is no noise and no sampling: the finalist is played at every turn, and the
/// lessons are the improved policy. With varied openings or a book (design-gumbel 9), the game draws at
/// its start whether it gets them; a game that does is played and recorded like any other from there.
///
/// # Errors
/// The network stopped answering, the search stopped, or the search or the game broke its contract,
/// which a book opening the rules refuse counts as.
pub fn play<E: Judge>(
    config: &SelfPlayConfig,
    eval: &mut E,
    seed: u64,
) -> Result<GameRecord, SelfPlayError> {
    let mut rng = SplitMix64::new(seed);
    let played_out = config.resign.is_some_and(|r| rng.next_f64() < r.played_out);
    // The openings' draws come after resignation's and only when their share is above 0, so a game
    // without them, or with a share of 0, is the game it was.
    let varied =
        config.opening.filter(|o| o.turns > 0 && o.share > 0.0 && rng.next_f64() < o.share);
    let from_book = config.book.as_ref().and_then(|book| {
        (book.share > 0.0 && rng.next_f64() < book.share).then(|| {
            let count = u64::try_from(book.openings.len()).unwrap_or(u64::MAX);
            usize::try_from(rng.below(count)).unwrap_or(0)
        })
    });
    let mut table = Table {
        config,
        eval,
        game: Phalanx::new(config.rules.clone()),
        search: Search::new(config.search),
        rng,
        actions: Vec::new(),
        mix: Vec::new(),
    };
    let mut s = config.rules.initial();
    let mut decisions = Vec::new();
    let mut samples = Vec::new();
    let mut would_resign = None;
    if let (Some(index), Some(book)) = (from_book, &config.book) {
        let opening: &[Decision] = book.openings.get(index).map_or(&[], Vec::as_slice);
        for &decision in opening {
            s = match decision {
                Decision::Action(action) => table.game.play(&s, action),
                Decision::Picks(picks) => table.game.play_joint(&s, picks),
            }
            .ok_or(SelfPlayError::Broken)?;
            decisions.push(decision);
        }
    }
    let outcome = loop {
        let ply = u32::try_from(decisions.len()).map_err(|_| SelfPlayError::Broken)?;
        let sampling = s.turn() <= config.sample_turns;
        match table.game.node(&s) {
            Node::Over(_) => break s.outcome().ok_or(SelfPlayError::Broken)?,
            Node::Move(player) => {
                if let Some(opening) = varied
                    && s.turn() <= opening.turns
                {
                    let action = table.opened(&s, player, opening.temperature)?;
                    decisions.push(Decision::Action(action));
                    s = table.game.play(&s, action).ok_or(SelfPlayError::Broken)?;
                    continue;
                }
                let moved = table.moved(&s, player, ply, sampling, played_out)?;
                let (action, sample) = match moved {
                    Moved::Resign(side, sample) => {
                        samples.extend(sample);
                        break Outcome { winner: Some(side.other()), reason: Reason::Resignation };
                    }
                    Moved::Play(action, sample) => (action, sample),
                };
                samples.extend(sample);
                if config.resign.is_some_and(|r| resigns(&table.search, player, r.threshold)) {
                    would_resign.get_or_insert((ply, side_of(player)));
                }
                decisions.push(Decision::Action(action));
                s = table.game.play(&s, action).ok_or(SelfPlayError::Broken)?;
            }
            Node::Joint(_) => {
                let (picks, sample) = table.picked(&s, ply, sampling)?;
                samples.extend(sample);
                decisions.push(Decision::Picks(picks));
                s = table.game.play_joint(&s, picks).ok_or(SelfPlayError::Broken)?;
            }
        }
    };
    Ok(GameRecord { seed, decisions, samples, outcome, turns: s.turn(), would_resign })
}

/// The seed of game `index` of a run of games seeded with `seed`: the first number of a generator
/// seeded with `seed + index`, as the arena seeds its pairs.
pub fn game_seed(seed: u64, index: usize) -> u64 {
    SplitMix64::new(seed.wrapping_add(u64::try_from(index).unwrap_or(u64::MAX))).next_u64()
}

/// What a run of games came to: each finished game with its number, and the games that failed.
#[derive(Debug, Default)]
struct Harvest {
    games: Vec<(usize, GameRecord)>,
    failures: Vec<(usize, SelfPlayError)>,
}

/// Many self-play games at once (design-achilles-v0.1 5.3), each on its own thread, all asking one
/// network through one batcher, which the driver serves.
pub struct Games {
    batcher: Batcher,
    finished: Arc<AtomicUsize>,
    coordinator: Option<JoinHandle<Harvest>>,
}

impl Games {
    /// Starts `games` games under `config`, `threads` at a time, the network's inputs with or without
    /// the extras. Game i is seeded by [`game_seed`]`(seed, i)`. Every thread joins the batcher before this
    /// returns, so the first batch waits for all of them.
    pub fn start(
        config: SelfPlayConfig,
        extras: bool,
        games: usize,
        threads: usize,
        seed: u64,
    ) -> Games {
        let batcher = Batcher::new();
        let finished = Arc::new(AtomicUsize::new(0));
        let next = Arc::new(AtomicUsize::new(0));
        let harvest = Arc::new(Mutex::new(Harvest::default()));
        let config = Arc::new(config);
        let workers: Vec<JoinHandle<()>> = (0..threads.clamp(1, games.max(1)))
            .map(|_| {
                let mut eval = NetEvaluator::new(batcher.join(), extras);
                let (batcher, finished, next, harvest, config) = (
                    batcher.clone(),
                    Arc::clone(&finished),
                    Arc::clone(&next),
                    Arc::clone(&harvest),
                    Arc::clone(&config),
                );
                thread::spawn(move || {
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= games || batcher.stopped() {
                            return;
                        }
                        let played = play(&config, &mut eval, game_seed(seed, index));
                        let mut store = harvest.lock().unwrap_or_else(PoisonError::into_inner);
                        match played {
                            Ok(record) => {
                                store.games.push((index, record));
                                finished.fetch_add(1, Ordering::Relaxed);
                            }
                            Err(SelfPlayError::Stopped) => return,
                            Err(e) => store.failures.push((index, e)),
                        }
                        if eval.failed() {
                            return;
                        }
                    }
                })
            })
            .collect();
        let closer = batcher.clone();
        let coordinator = thread::spawn(move || {
            for worker in workers {
                // A worker that panicked has left its games unplayed.
                let _ = worker.join();
            }
            closer.close();
            let mut harvest =
                core::mem::take(&mut *harvest.lock().unwrap_or_else(PoisonError::into_inner));
            harvest.games.sort_unstable_by_key(|&(index, _)| index);
            harvest.failures.sort_unstable_by_key(|&(index, _)| index);
            harvest
        });
        Games { batcher, finished, coordinator: Some(coordinator) }
    }

    /// The batcher the games ask through, for the driver to serve.
    pub const fn batcher(&self) -> &Batcher {
        &self.batcher
    }

    /// How many games have finished.
    pub fn finished(&self) -> usize {
        self.finished.load(Ordering::Relaxed)
    }

    /// Stops the games: the ones in progress are abandoned, and no more start.
    pub fn stop(&self) {
        self.batcher.stop();
    }

    /// Waits for the games to end, and returns the finished ones in the order of their numbers, and the
    /// numbers of those that failed with why. The driver must go on serving the batcher until it is done,
    /// or stop it, or this waits for ever.
    pub fn finish(mut self) -> (Vec<GameRecord>, Vec<(usize, SelfPlayError)>) {
        let harvest = self.coordinator.take().map(JoinHandle::join);
        match harvest {
            Some(Ok(harvest)) => {
                (harvest.games.into_iter().map(|(_, record)| record).collect(), harvest.failures)
            }
            _ => (Vec::new(), Vec::new()),
        }
    }
}

impl Drop for Games {
    fn drop(&mut self) {
        // Unfinished games are abandoned, and their threads end.
        if let Some(coordinator) = self.coordinator.take() {
            self.batcher.stop();
            let _ = coordinator.join();
        }
    }
}

#[cfg(test)]
mod tests {
    //! The picks at a joint pick, from hand-built combats (design-achilles-v0.1 3.3). A self-play game
    //! meets them only where its moves happen to lead.
    use phalanx_ai::Phalanx;
    use phalanx_core::{Ruleset, Side, State};
    use phalanx_search::{Evaluator, Search, SplitMix64};

    use super::{Judge, SelfPlayConfig, Table};
    use crate::record::{Lesson, Sample};

    /// Even chances: every option alike, and every position level.
    struct Even;

    impl Evaluator<Phalanx> for Even {
        fn value(&mut self, _: &Phalanx, _: &State) -> f32 {
            0.0
        }
    }

    impl Judge for Even {}

    /// Q39 after g5-g6:NW, the combat pending (spec 3.9): Athens' g6 picks f6 or g7, and Sparta's e5
    /// picks e4 or d4.
    const BOTH_PICK: &str = "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    /// The same without Athens' d4: e5 has only e4 in front, so only g6 picks.
    const ATHENS_PICKS: &str =
        "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    /// The picks at `ppn`, not sampling, and the lesson kept, from a table searching with `config`.
    fn picked(config: &SelfPlayConfig, ppn: &str) -> ([u32; 2], Option<Sample>) {
        let s = config.rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"));
        let mut eval = Even;
        let mut table = Table {
            config,
            eval: &mut eval,
            game: Phalanx::new(config.rules.clone()),
            search: Search::new(config.search),
            rng: SplitMix64::new(1),
            actions: Vec::new(),
            mix: Vec::new(),
        };
        table.picked(&s, 7, false).expect("a searched pick")
    }

    #[test]
    fn a_one_sided_pick_is_searched_in_full_and_kept() {
        let rules = Ruleset::default();
        let s: State = rules.parse(ATHENS_PICKS).expect("a position");
        let strikers = rules.strikers(&s);
        assert_eq!(
            (strikers.choosers(Side::Athens).count(), strikers.choosers(Side::Sparta).count()),
            (1, 0)
        );
        let config = SelfPlayConfig { full: 4, noise: None, ..SelfPlayConfig::baseline(rules) };
        let (picks, sample) = picked(&config, ATHENS_PICKS);
        // With even chances, four simulations take g6's two options in turn, two each. The most visited,
        // then the better, then the lower is option 0: f6.
        assert_eq!(picks, [0, 0]);
        let sample = sample.expect("every pick is searched in full, and so kept");
        assert_eq!(sample.ply, 7);
        assert_eq!(sample.lesson, Lesson::Pick { side: Side::Athens, visits: vec![2, 2] });
    }

    #[test]
    fn a_quick_pick_teaches_nothing() {
        let config = SelfPlayConfig {
            quick: 2,
            full_share: 0.0,
            picks_full: false,
            noise: None,
            ..SelfPlayConfig::baseline(Ruleset::default())
        };
        let (picks, sample) = picked(&config, ATHENS_PICKS);
        assert_eq!(picks, [0, 0], "one visit each, and the lower of the tied");
        assert_eq!(sample, None);
    }

    #[test]
    fn a_blind_pick_keeps_both_mixes_and_draws_from_them_purified() {
        let config = SelfPlayConfig {
            full: 4,
            purify: 0.6,
            noise: None,
            ..SelfPlayConfig::baseline(Ruleset::default())
        };
        let (picks, sample) = picked(&config, BOTH_PICK);
        // Where every position is level, regret matching never moves either side off the even mix. Purified
        // at 0.6, above both options' ½, each mix keeps only its first option, so both picks are 0.
        assert_eq!(picks, [0, 0]);
        let sample = sample.expect("a full search, kept");
        assert_eq!(
            sample.lesson,
            Lesson::Blind([vec![0.5, 0.5], vec![0.5, 0.5]]),
            "the mixes before purifying"
        );
    }
}
