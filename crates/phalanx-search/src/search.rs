//! The search (spec 6.8, design-diogenes 1): Monte Carlo tree search over any [`Game`], with PUCT where
//! one player chooses and regret matching+ where both pick blind.
//!
//! Each simulation walks down the tree from the root, adds one new position, values it, and passes the
//! value back up. Where one player chooses, the walk tries every option once and then takes the option
//! with the best PUCT score. Where both pick blind, it tries every combination once; after that each visit
//! draws the combination to refine from both players' mixes, and on the way back up plays a round of
//! regret matching+ on the table of the children's values. A joint pick passes up the table's value under
//! the average mixes, so the share of even picks never drags it toward the average of all combinations.
//!
//! Where a network guides the search (spec 6.9, design-achilles 1), each new position where one player
//! chooses gets its value and a prior for each option from one call to the evaluator. The walk then weighs
//! every option by PUCT with those priors, counting an untried option at the first-play value. In
//! self-play, noise may be mixed into the root's priors first (spec 6.10).
//!
//! Under the Gumbel rules (design-gumbel 1), the root instead samples a few candidates from the priors
//! with Gumbel noise, spends its budget on them by sequential halving and plays the finalist, leaving the
//! improved policy as its lesson; below the root, each vertex visits the option whose share of the visits
//! lags its improved policy most. The arithmetic is in [`crate::gumbel`].

use core::cmp::Ordering;

use crate::game::{Game, Node, Player};
use crate::gumbel::{
    FLOOR, Gumbel, InteriorRule, RootRule, gumbel, halving_plan, improved, lagging, top_k, v_mix,
};
use crate::noise::RootNoise;
use crate::rng::SplitMix64;

/// A search's settings (design-diogenes 1.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Simulations per search: the budget.
    pub simulations: u32,
    /// PUCT's exploration at few visits, 0 or more.
    pub c_init: f64,
    /// How slowly PUCT's exploration grows with visits, above 0: `c(N) = c_init + ln((N + c_base + 1) /
    /// c_base)`.
    pub c_base: f64,
    /// The share of even picks, from 0 to 1, where both players pick blind.
    pub even_share: f64,
    /// Where both players pick blind among more combinations than this, the search uses sampled regret
    /// matching, which needs no full table (design-diogenes M1).
    pub table_limit: u32,
    /// What an option not yet tried is worth where one player chooses: Diogenes' untried-first rule, or a
    /// first-play value under which a network's priors guide the search (spec 6.9, design-achilles 1.2).
    pub first_play: FirstPlay,
    /// Noise mixed into the priors at the root, where a network guides the search and one player chooses
    /// there (spec 6.10): self-play's exploration. `None` searches the priors as the network gives them.
    pub root_noise: Option<RootNoise>,
    /// How the root chooses (design-gumbel 2): PUCT over every option, with the root noise if any, or
    /// Gumbel-top-k candidates and sequential halving, which need a network's priors and take no noise.
    pub root: RootRule,
    /// How the vertices below the root choose (design-gumbel 1.5): PUCT, or the option whose share of
    /// the visits lags its improved policy most.
    pub interior: InteriorRule,
    /// The Gumbel rules' constants (design-gumbel M3), for whichever of `root` and `interior` is Gumbel.
    pub gumbel: Gumbel,
}

impl Default for Settings {
    /// Diogenes v0.1's settings: 3,000 simulations, AlphaZero's `c_init` of 1.25 and `c_base` of 19,652, a
    /// tenth of even picks, tables of up to 64 combinations, every option tried once before any is tried
    /// twice, no root noise, and PUCT at the root and below. The budget and `c_init` are the acceptance
    /// sweep's choice (design-diogenes 5): the smallest budget that won all 40 of its games against the
    /// one-move player.
    fn default() -> Settings {
        Settings {
            simulations: 3_000,
            c_init: 1.25,
            c_base: 19_652.0,
            even_share: 0.1,
            table_limit: 64,
            first_play: FirstPlay::Untried,
            root_noise: None,
            root: RootRule::Puct,
            interior: InteriorRule::Puct,
            gumbel: Gumbel::default(),
        }
    }
}

/// What an option the search has not yet tried is worth, where one player chooses (spec 6.9,
/// design-achilles 1.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FirstPlay {
    /// Every option is tried once, in order, before any is tried twice, and the priors are equal: Diogenes
    /// v0.1's rule (design-diogenes D3). The search asks for no priors.
    Untried,
    /// A network guides the search, and an untried option is worth this much to the chooser: 0, an even
    /// result, in AlphaZero.
    Fixed(f64),
    /// A network guides the search, and an untried option is worth the position's own value to the
    /// chooser, less this much times the square root of the priors of the options tried there: 0.2 in
    /// KataGo, after Leela Zero.
    Reduced(f64),
}

/// A guess at the value of a position the search sees no further than (design-diogenes D1), and, where a
/// network guides the search, a prior for each of its options (design-achilles 1.3).
pub trait Evaluator<G: Game> {
    /// The first player's value of `s`, a position that is not over, between −1 and 1.
    fn value(&mut self, game: &G, s: &G::State) -> f32;

    /// The first player's value of `s` and a prior for each of its options, as a network gives both in
    /// one call. A guided search asks this, in place of [`value`](Evaluator::value), of every new position
    /// where one player chooses (design-achilles M1).
    ///
    /// It writes one weight per option into `priors`, in the order of `choices`: finite and 0 or more,
    /// with a positive total. The search scales them to sum to 1, and stops with [`SearchError::Priors`]
    /// at anything else. By default it gives `value` and equal weights.
    fn evaluate(
        &mut self,
        game: &G,
        s: &G::State,
        choices: Choices<'_, G::Action>,
        priors: &mut Vec<f64>,
    ) -> f32 {
        priors.clear();
        priors.resize(choices.count(), 1.0);
        self.value(game, s)
    }
}

/// What one player chooses among at a position (design-achilles 1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choices<'a, A> {
    /// The player moves: one of these actions, in the game's order.
    Actions(Player, &'a [A]),
    /// A joint pick where only this player chooses: a pick below this count.
    Picks(Player, u32),
}

impl<A> Choices<'_, A> {
    /// Who chooses.
    pub const fn player(&self) -> Player {
        match self {
            Choices::Actions(player, _) | Choices::Picks(player, _) => *player,
        }
    }

    /// How many options there are.
    pub fn count(&self) -> usize {
        match self {
            Choices::Actions(_, actions) => actions.len(),
            Choices::Picks(_, n) => index(*n),
        }
    }
}

/// Why a search stopped: the game broke its contract (design-diogenes M6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchError {
    /// A position where a player moves listed no actions.
    NoActions,
    /// A joint pick offered a player no options.
    NoOptions,
    /// The game refused an action or a pick it had offered.
    Refused,
    /// The evaluator's priors for a position were not one finite weight of 0 or more per option, with a
    /// positive total (design-achilles M3).
    Priors,
    /// The root noise was not noise: a weight outside 0 to 1, or a concentration that is not finite and
    /// above 0 (spec 6.10).
    Noise,
    /// The game's pick filter gave an option past the player's count (design-v3-diogenes-v0.2 D2).
    Filter,
    /// The Gumbel rules were asked for without a network's priors, or with constants that are not
    /// constants (design-gumbel 2).
    Rule,
}

/// What decides at a vertex of the search's tree: at its root ([`Search::root`]), or anywhere in it
/// ([`Search::vertex`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Root {
    /// The game is over, with this payoff to the first player.
    Over(f32),
    /// The player moves.
    Move(Player),
    /// A joint pick where only this player chooses.
    Pick(Player),
    /// A joint pick where both players choose, among these counts of options, the first player's first.
    Pair([u32; 2]),
}

/// No vertex: the end of a list of children.
const NONE: usize = usize::MAX;

/// A pick the game's filter has not yet been asked about.
const UNASKED: u32 = u32::MAX;

/// A joint pick whose filter's answers are not yet laid out.
const NO_ANSWERS: u32 = u32::MAX;

/// What decides at a vertex of the tree.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Over(f32),
    Move(Player),
    /// A joint pick where only this player chooses, among this many options; the other player's pick
    /// is 0.
    Pick(Player, u32),
    Pair([u32; 2]),
}

impl Kind {
    /// What decides here, as the window reports it.
    const fn decides(self) -> Root {
        match self {
            Kind::Over(payoff) => Root::Over(payoff),
            Kind::Move(player) => Root::Move(player),
            Kind::Pick(player, _) => Root::Pick(player),
            Kind::Pair(counts) => Root::Pair(counts),
        }
    }

    /// What decides at a position, as the game describes it.
    fn of(node: Node) -> Result<Kind, SearchError> {
        Ok(match node {
            Node::Over(payoff) => Kind::Over(payoff),
            Node::Move(player) => Kind::Move(player),
            Node::Joint([first, second]) => match (first, second) {
                (0, _) | (_, 0) => return Err(SearchError::NoOptions),
                (n, 1) => Kind::Pick(Player::First, n),
                (1, n) => Kind::Pick(Player::Second, n),
                (n0, n1) => Kind::Pair([n0, n1]),
            },
        })
    }
}

/// A position in the tree.
#[derive(Clone, Copy)]
struct Vertex<S> {
    state: S,
    kind: Kind,
    /// The simulations that passed through it, the one that created it included.
    visits: u32,
    /// The values passed up through it, to the first player.
    total: f64,
    /// Its first and last children, in the order they were created, and its next sibling.
    first: usize,
    last: usize,
    next: usize,
    /// How many children it has.
    created: u32,
    /// Its option at its parent: an action's or one player's pick as `[option, 0]`, or both players'
    /// picks.
    option: [u32; 2],
    /// Whether its options are set up: a move's actions listed, a joint pick's tallies laid out.
    expanded: bool,
    /// A move's or one player's pick's number of options, once expanded.
    options: u32,
    /// Where its actions start in `actions` (a move), or its tallies in `tables` (both players pick).
    data: usize,
    /// Where a network guides the search: where its options' priors start in `priors`, and their children
    /// in `links`.
    edges: usize,
    /// At a joint pick where the game's filter has been asked: where its answers start in `answers`, or
    /// `NO_ANSWERS` before. A `u32` fits in the vertex's padding, so the vertex is no bigger for it.
    answers: u32,
    /// The evaluator's value of its position to the first player when it was created, the network's where
    /// one guides the search: the Gumbel rules' mixed value starts from it (design-gumbel M4).
    net_value: f64,
}

impl<S: Copy> Vertex<S> {
    fn new(state: S, kind: Kind, option: [u32; 2]) -> Vertex<S> {
        Vertex {
            state,
            kind,
            visits: 0,
            total: 0.0,
            first: NONE,
            last: NONE,
            next: NONE,
            created: 0,
            option,
            expanded: false,
            options: 0,
            data: 0,
            edges: 0,
            answers: NO_ANSWERS,
            net_value: 0.0,
        }
    }

    /// The mean of the values passed up through it, to the first player.
    fn mean(&self) -> f64 {
        self.total / f64::from(self.visits.max(1))
    }
}

/// The sign that turns a value to the first player into one to `player`.
const fn sign_of(player: Player) -> f64 {
    match player {
        Player::First => 1.0,
        Player::Second => -1.0,
    }
}

/// Working space for the improved policy at one vertex (design-gumbel 1.4): option by option, the
/// child's visits, its value to the chooser, the completed value, the log-prior and the improved
/// probability.
#[derive(Clone, Debug, Default)]
struct Policy {
    counts: Vec<u32>,
    values: Vec<Option<f64>>,
    completed: Vec<f64>,
    logits: Vec<f64>,
    improved: Vec<f64>,
}

impl Policy {
    fn clear(&mut self) {
        self.counts.clear();
        self.values.clear();
        self.completed.clear();
        self.logits.clear();
        self.improved.clear();
    }
}

/// The improved policy at the vertex `at` of `tree`, where `player` chooses (design-gumbel 1.4), into
/// `scratch`: each option's visits and value to the chooser, the completed values with the mixed value
/// for the unvisited, the log-priors, and `softmax(log-prior + σ(completed))`. Empty at a vertex without
/// priors.
fn improve<S: Copy>(
    settings: &Settings,
    tree: &[Vertex<S>],
    priors: &[f64],
    links: &[usize],
    at: usize,
    player: Player,
    scratch: &mut Policy,
) {
    scratch.clear();
    let Some(vertex) = tree.get(at) else { return };
    let span = vertex.edges..vertex.edges + index(vertex.options);
    let (Some(priors), Some(links)) = (priors.get(span.clone()), links.get(span)) else {
        return;
    };
    let sign = sign_of(player);
    for &child in links {
        match tree.get(child) {
            Some(c) if child != NONE && c.visits > 0 => {
                scratch.counts.push(c.visits);
                scratch.values.push(Some(sign * c.mean()));
            }
            _ => {
                scratch.counts.push(0);
                scratch.values.push(None);
            }
        }
    }
    let mixed = v_mix(sign * vertex.net_value, priors, &scratch.values, &scratch.counts);
    scratch.completed.extend(scratch.values.iter().map(|v| v.unwrap_or(mixed)));
    scratch.logits.extend(priors.iter().map(|&p| p.max(FLOOR).ln()));
    let max_visits = scratch.counts.iter().copied().max().unwrap_or(0);
    improved(
        &scratch.logits,
        &scratch.completed,
        &settings.gumbel,
        max_visits,
        &mut scratch.improved,
    );
}

/// Where one step of the walk down the tree leads.
enum Step {
    /// Into an existing child.
    Into(usize),
    /// To a child just created, with its value.
    New(usize, f64),
}

/// An index for a count the game gave as a `u32`.
fn index(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

/// Where the tallies of a joint pick with counts `[n0, n1]` lie, from its start in `tables`: the first
/// player's regrets, the second's, the first player's average weights, the second's, and the round count.
fn table_len([n0, n1]: [u32; 2]) -> usize {
    2 * (index(n0) + index(n1)) + 1
}

/// Writes regret matching's current mix into `out`: the positive tallies, scaled to sum to 1, or an even
/// mix when none is positive.
fn current_mix(tallies: &[f64], out: &mut [f64]) {
    let positive: f64 = tallies.iter().map(|&r| r.max(0.0)).sum();
    #[expect(clippy::cast_precision_loss, reason = "a count of options is far below 2⁵³")]
    let even = 1.0 / tallies.len().max(1) as f64;
    for (slot, &r) in out.iter_mut().zip(tallies) {
        *slot = if positive > 0.0 { r.max(0.0) / positive } else { even };
    }
}

/// Blends a share of even picks into `mix` in place.
fn with_share(mix: &mut [f64], share: f64) {
    #[expect(clippy::cast_precision_loss, reason = "a count of options is far below 2⁵³")]
    let even = share / mix.len().max(1) as f64;
    for p in mix.iter_mut() {
        *p = (1.0 - share) * *p + even;
    }
}

/// Checks the evaluator's weights for a position with `count` options, and scales them to sum to 1
/// (design-achilles M3): one finite weight of 0 or more per option, with a positive, finite total.
fn normalise(weights: &mut [f64], count: usize) -> Result<(), SearchError> {
    let total: f64 = weights.iter().sum();
    let each = weights.iter().all(|w| w.is_finite() && *w >= 0.0);
    if weights.len() != count || !each || !total.is_finite() || total <= 0.0 {
        return Err(SearchError::Priors);
    }
    for w in weights.iter_mut() {
        *w /= total;
    }
    Ok(())
}

/// A vertex of the search's tree, as [`Search::vertex`] shows it (design-achilles 1.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View<'a, S> {
    /// Its position.
    pub state: &'a S,
    /// What decides there.
    pub decides: Root,
    /// Its option at its parent: an action's place in the list or one player's pick as `[option, 0]`, or
    /// both players' picks; `[0, 0]` for the root.
    pub option: [u32; 2],
    /// The simulations that passed through it, the one that created it included.
    pub visits: u32,
    /// The mean of the values passed up through it, to the first player: 0 before any.
    pub value: f32,
}

/// One option where one player chooses, as the search weighs it now (design-achilles 1.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weighed {
    /// Its prior: the network's, scaled to sum to 1 over the options, or 1/n under Diogenes' rule.
    pub prior: f64,
    /// The simulations that went through its child.
    pub visits: u32,
    /// Its child's mean to the chooser, or `None` while it is untried.
    pub value: Option<f64>,
    /// PUCT's exploration: `c(N) · prior · √N / (1 + visits)`.
    pub bonus: f64,
    /// Its value, or the first-play value while it is untried, plus its bonus: +∞ for an untried option
    /// under Diogenes' rule, which tries every option once first.
    pub score: f64,
    /// Its child's vertex, once it has one.
    pub child: Option<usize>,
}

/// A Monte Carlo tree search over `G` (spec 6.8, design-diogenes 1). It keeps its buffers between runs,
/// so once they have grown, a run allocates nothing.
pub struct Search<G: Game> {
    settings: Settings,
    tree: Vec<Vertex<G::State>>,
    /// The actions of every expanded move, each move's in one run.
    actions: Vec<G::Action>,
    /// A scratch list for the game to write a position's actions into.
    listed: Vec<G::Action>,
    /// The tallies of every expanded joint pick where both players choose.
    tables: Vec<f64>,
    /// The vertices of the current simulation, the root first.
    path: Vec<usize>,
    /// Working space for a round of regret matching.
    scratch: Vec<f64>,
    /// Where a network guides the search: each option's prior, scaled to sum to 1 at its vertex.
    priors: Vec<f64>,
    /// Beside `priors`: each option's child, or `NONE` while it is untried.
    links: Vec<usize>,
    /// The evaluator's weights for the position being expanded, before they are checked and scaled.
    hunches: Vec<f64>,
    /// The game's pick filter's answers at each joint pick where the search asked it
    /// (design-v3-diogenes-v0.2 M5): one for each option of each player who chooses there, the first
    /// player's first, `UNASKED` until asked.
    answers: Vec<u32>,
    /// Simulations run by the last search.
    spent: u32,
    /// Under a Gumbel root (design-gumbel 1): each root option's log-prior and Gumbel draw, the
    /// candidates still in, and the finalist once the halving is done.
    logits: Vec<f64>,
    gumbels: Vec<f64>,
    candidates: Vec<u32>,
    finalist: Option<u32>,
    /// Working space for the ranking of the candidates, and for the improved policy at a vertex.
    ranks: Vec<(f64, u32)>,
    policy: Policy,
}

impl<G: Game> Search<G> {
    /// A search with `settings`, before its first run.
    pub fn new(settings: Settings) -> Search<G> {
        Search {
            settings,
            tree: Vec::new(),
            actions: Vec::new(),
            listed: Vec::new(),
            tables: Vec::new(),
            path: Vec::new(),
            scratch: Vec::new(),
            priors: Vec::new(),
            links: Vec::new(),
            hunches: Vec::new(),
            answers: Vec::new(),
            spent: 0,
            logits: Vec::new(),
            gumbels: Vec::new(),
            candidates: Vec::new(),
            finalist: None,
            ranks: Vec::new(),
            policy: Policy::default(),
        }
    }

    /// The settings.
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Replaces the settings for the runs to come. Each run builds a fresh tree, so one search can run
    /// with a full budget for one decision and a quick one for the next (spec 6.10).
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// Searches from `root` for the settings' simulations, valuing new positions with `eval` and drawing
    /// joint picks with `rng`. A finished root needs no simulation. Each run builds a fresh tree.
    ///
    /// Where a network guides the search and one player chooses at the root, the root gets its priors
    /// before the first simulation, and the settings' root noise, if any, is mixed into them with `rng`'s
    /// first draws (spec 6.10). Under a Gumbel root, `rng`'s first draws are the Gumbel noise instead,
    /// one for each option (design-gumbel 1.1).
    ///
    /// # Errors
    /// The game broke its contract: a move listed no actions, a joint pick offered a player no options,
    /// or the game refused an action or a pick it offered. Or, where a network guides the search, the
    /// evaluator's priors were not probabilities, or the root noise was not noise, or noise was asked for
    /// under a Gumbel root. Or the Gumbel rules were asked for without a network's priors or with constants
    /// that are not constants. The search stops where it was.
    pub fn run<E: Evaluator<G>>(
        &mut self,
        game: &G,
        root: &G::State,
        eval: &mut E,
        rng: &mut SplitMix64,
    ) -> Result<(), SearchError> {
        self.tree.clear();
        self.actions.clear();
        self.tables.clear();
        self.priors.clear();
        self.links.clear();
        self.answers.clear();
        self.path.clear();
        self.candidates.clear();
        self.finalist = None;
        self.spent = 0;
        let kind = Kind::of(game.node(root))?;
        self.tree.push(Vertex::new(*root, kind, [0, 0]));
        if matches!(kind, Kind::Over(_)) {
            return Ok(());
        }
        let chooses = matches!(kind, Kind::Move(_) | Kind::Pick(..));
        let gumbel_root = self.settings.root == RootRule::Gumbel;
        let gumbel_inside = self.settings.interior == InteriorRule::Gumbel;
        if chooses && gumbel_root && !self.guided() {
            return Err(SearchError::Rule);
        }
        if self.guided() && chooses {
            if (gumbel_root || gumbel_inside) && !self.settings.gumbel.is_valid() {
                return Err(SearchError::Rule);
            }
            // A network gives the root its priors before the first simulation, and its value, which only
            // the Gumbel rules' mixed value uses (design-gumbel M4).
            let value = self.consult(game, eval, root, kind)?;
            self.tree[0].net_value = value;
            if gumbel_root {
                if self.settings.root_noise.is_some() {
                    return Err(SearchError::Noise);
                }
                self.settle(0);
                return self.gumbel_root(game, eval, rng);
            }
            if let Some(noise) = self.settings.root_noise {
                noise.mix(&mut self.hunches, rng, &mut self.scratch).ok_or(SearchError::Noise)?;
            }
            self.settle(0);
        }
        while self.spent < self.settings.simulations {
            self.simulate(game, eval, rng, None)?;
            self.spent += 1;
        }
        Ok(())
    }

    /// What decides at the root, or `None` before the first run.
    pub fn root(&self) -> Option<Root> {
        self.tree.first().map(|root| root.kind.decides())
    }

    /// The simulations the last run spent.
    pub const fn simulations(&self) -> u32 {
        self.spent
    }

    /// The vertices in the tree: at most one a simulation, plus the root.
    pub fn nodes(&self) -> usize {
        self.tree.len()
    }

    /// The root's value to the first player: its payoff if the game is over; under a Gumbel root with a
    /// finalist that has been visited, the finalist's child's mean, the value of the move the search chose
    /// (design-gumbel 2); otherwise the mean of the values passed up through the root, or 0 before any
    /// simulation.
    pub fn value(&self) -> f32 {
        if let Some(option) = self.finalist
            && let Some(child) = self.root_child(option)
            && child.visits > 0
        {
            return narrow(child.mean());
        }
        match self.tree.first() {
            Some(Vertex { kind: Kind::Over(payoff), .. }) => *payoff,
            Some(root) if root.visits > 0 => narrow(root.mean()),
            _ => 0.0,
        }
    }

    /// The visits of the root's child for `option`: an action's place in the list, a pick, or both
    /// players' combination in row-major order. 0 for an option without a child.
    pub fn visits(&self, option: u32) -> u32 {
        self.root_child(option).map_or(0, |child| child.visits)
    }

    /// The value to the first player of the root's child for `option`, if it has one.
    pub fn child_value(&self, option: u32) -> Option<f32> {
        self.root_child(option).map(|child| narrow(child.mean()))
    }

    /// Where one player chooses at the root, its most visited option. Among equally visited options it is
    /// the one with the best value to the chooser, and then the lowest: with a budget near the number of
    /// options, many share the most visits (design-diogenes M5). A guided search creates its children out of
    /// order, so the lowest is compared, not the first created. Under a Gumbel root, the finalist
    /// (design-gumbel 1.3).
    pub fn best(&self) -> Option<u32> {
        if let Some(option) = self.finalist {
            return Some(option);
        }
        let root = self.tree.first()?;
        let (Kind::Move(player) | Kind::Pick(player, _)) = root.kind else { return None };
        let mut best: Option<(u32, f64, u32)> = None;
        for child in self.children(0) {
            let vertex = &self.tree[child];
            let value = match player {
                Player::First => vertex.mean(),
                Player::Second => -vertex.mean(),
            };
            let better = best.is_none_or(|(visits, best_value, best_option)| {
                let lower = vertex.option[0] < best_option;
                let tied = value.partial_cmp(&best_value) == Some(Ordering::Equal);
                vertex.visits > visits
                    || (vertex.visits == visits && (value > best_value || (tied && lower)))
            });
            if better {
                best = Some((vertex.visits, value, vertex.option[0]));
            }
        }
        best.map(|(_, _, option)| option)
    }

    /// Under a Gumbel root, after a run: the improved policy over the root's options (design-gumbel 1.4),
    /// `softmax(log-prior + σ(completed Q))`, written into `out` after clearing it, in option order. It is
    /// the lesson a training game keeps. Empty under any other root, or before a run.
    pub fn target(&mut self, out: &mut Vec<f64>) {
        out.clear();
        if self.finalist.is_none() {
            return;
        }
        let Some(root) = self.tree.first() else { return };
        let (Kind::Move(player) | Kind::Pick(player, _)) = root.kind else { return };
        self.improved_at(0, player);
        out.extend_from_slice(&self.policy.improved);
    }

    /// Under a Gumbel root, after a run: the candidates the root sampled, in their final ranking, the
    /// finalist first (design-gumbel 1.1); empty otherwise.
    pub fn candidates(&self) -> &[u32] {
        if self.finalist.is_some() { &self.candidates } else { &[] }
    }

    /// Where a player moves at the root, the action of `option`.
    pub fn action(&self, option: u32) -> Option<G::Action> {
        let root = self.tree.first()?;
        match root.kind {
            Kind::Move(_) if root.expanded && option < root.options => {
                self.actions.get(root.data + index(option)).copied()
            }
            _ => None,
        }
    }

    /// Where both players choose at the root, `player`'s average mix, written into `out`: even before any
    /// round of regret matching. Empty at any other root.
    pub fn mix(&self, player: Player, out: &mut Vec<f64>) {
        out.clear();
        let Some(root) = self.tree.first() else { return };
        let Kind::Pair([n0, n1]) = root.kind else { return };
        let (start, n) = match player {
            Player::First => (index(n0) + index(n1), index(n0)),
            Player::Second => (2 * index(n0) + index(n1), index(n1)),
        };
        let weights: &[f64] = if root.expanded {
            self.tables.get(root.data + start..root.data + start + n).unwrap_or(&[])
        } else {
            &[]
        };
        let sum: f64 = weights.iter().sum();
        if sum > 0.0 {
            out.extend(weights.iter().map(|w| w / sum));
        } else {
            #[expect(clippy::cast_precision_loss, reason = "a count of options is far below 2⁵³")]
            let even = 1.0 / n.max(1) as f64;
            out.resize(n, even);
        }
    }

    /// The vertices the last simulation passed through, the root first: the last is the one it created, if
    /// it created one (design-achilles 1.5). Empty before a run's first simulation.
    pub fn path(&self) -> &[usize] {
        &self.path
    }

    /// The vertex `at` of the tree, the root being 0: a read-only view (design-achilles 1.5). `None` past
    /// the end.
    pub fn vertex(&self, at: usize) -> Option<View<'_, G::State>> {
        let vertex = self.tree.get(at)?;
        Some(View {
            state: &vertex.state,
            decides: vertex.kind.decides(),
            option: vertex.option,
            visits: vertex.visits,
            value: narrow(vertex.mean()),
        })
    }

    /// Where one player chooses at the vertex `at`: each option as the search weighs it now, in option
    /// order, written into `out` after clearing it; and the option the search's rule takes next through
    /// `at` (design-achilles 1.5), which at a pick the game's filter may still replace
    /// (design-v3-diogenes-v0.2 D2). `None`, with `out` empty, at a vertex where one player does not
    /// choose, or whose options are not yet set up, or past the end.
    ///
    /// Under the Gumbel rules (design-gumbel 2), `bonus` is σ of the option's completed value and `score`
    /// the rule's own: at a Gumbel root, `g + log-prior + σ`, and the option returned is the finalist;
    /// below it, `π′(a) − N(a) / (1 + ΣN)`, and the option returned is the one that lags most.
    pub fn weigh(&self, at: usize, out: &mut Vec<Weighed>) -> Option<u32> {
        out.clear();
        let vertex = self.tree.get(at)?;
        let (Kind::Move(player) | Kind::Pick(player, _)) = vertex.kind else { return None };
        if !vertex.expanded {
            return None;
        }
        if self.guided() {
            let gumbel = if at == 0 {
                self.settings.root == RootRule::Gumbel
            } else {
                self.settings.interior == InteriorRule::Gumbel
            };
            if gumbel {
                return self.weigh_gumbel(at, player, out);
            }
            self.each_guided(at, player, |_, weighed| out.push(weighed));
            return Some(self.choose(at, player));
        }
        // Diogenes' rule, in `puct`'s own arithmetic: each option once, in order, then PUCT with equal priors.
        let parent = f64::from(vertex.visits);
        let Settings { c_init, c_base, .. } = self.settings;
        let c = c_init + ((parent + c_base + 1.0) / c_base).ln();
        let scale = c / f64::from(vertex.options.max(1)) * parent.sqrt();
        let prior = 1.0 / f64::from(vertex.options.max(1));
        let sign = match player {
            Player::First => 1.0,
            Player::Second => -1.0,
        };
        let mut children = self.children(at);
        for _ in 0..vertex.options {
            out.push(match children.next() {
                Some(child) => {
                    let tried = &self.tree[child];
                    let value = sign * tried.mean();
                    let bonus = scale / (1.0 + f64::from(tried.visits));
                    let (visits, score) = (tried.visits, value + bonus);
                    Weighed { prior, visits, value: Some(value), bonus, score, child: Some(child) }
                }
                None => Weighed {
                    prior,
                    visits: 0,
                    value: None,
                    bonus: scale,
                    score: f64::INFINITY,
                    child: None,
                },
            });
        }
        if vertex.created < vertex.options {
            return Some(vertex.created);
        }
        Some(self.tree[self.puct(at, player)].option[0])
    }

    /// Where both players choose at the vertex `at`: `player`'s mix, written into `out` after clearing it
    /// (design-achilles 1.5). With `current`, the mix the next draw there uses: regret matching+'s current
    /// mix with the even share blended in. Otherwise the average mix, which is what the vertex passes up.
    /// Even before the tallies are laid out; empty anywhere else.
    pub fn mixes(&self, at: usize, player: Player, current: bool, out: &mut Vec<f64>) {
        out.clear();
        let Some(vertex) = self.tree.get(at) else { return };
        let Kind::Pair([n0, n1]) = vertex.kind else { return };
        let (n0, n1) = (index(n0), index(n1));
        let (regrets, average, n) = match player {
            Player::First => (0, n0 + n1, n0),
            Player::Second => (n0, 2 * n0 + n1, n1),
        };
        let tallies = if vertex.expanded {
            self.tables.get(
                vertex.data
                    ..vertex.data
                        + table_len([
                            u32::try_from(n0).unwrap_or(u32::MAX),
                            u32::try_from(n1).unwrap_or(u32::MAX),
                        ]),
            )
        } else {
            None
        };
        #[expect(clippy::cast_precision_loss, reason = "a count of options is far below 2⁵³")]
        let even = 1.0 / n.max(1) as f64;
        out.resize(n, even);
        if current {
            if let Some(regret) = tallies.and_then(|t| t.get(regrets..regrets + n)) {
                current_mix(regret, out);
            }
            with_share(out, self.settings.even_share);
            return;
        }
        let weights = tallies.and_then(|t| t.get(average..average + n)).unwrap_or(&[]);
        let sum: f64 = weights.iter().sum();
        if sum > 0.0 {
            for (slot, w) in out.iter_mut().zip(weights) {
                *slot = w / sum;
            }
        }
    }

    /// The children of the vertex `at`, in the order they were created: none past the end.
    pub fn children(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        let first = self.tree.get(at).map_or(NONE, |v| v.first);
        core::iter::successors((first != NONE).then_some(first), |&child| {
            let next = self.tree[child].next;
            (next != NONE).then_some(next)
        })
    }

    /// The root's child for `option`.
    fn root_child(&self, option: u32) -> Option<&Vertex<G::State>> {
        let root = self.tree.first()?;
        let key = match root.kind {
            Kind::Pair([_, n1]) => [option / n1, option % n1],
            _ => [option, 0],
        };
        self.children(0).map(|child| &self.tree[child]).find(|child| child.option == key)
    }

    /// One simulation: down the tree to a new position or a finished game, then its value back up. Under
    /// a Gumbel root, `forced` is the candidate the first step goes through (design-gumbel 1.2).
    fn simulate<E: Evaluator<G>>(
        &mut self,
        game: &G,
        eval: &mut E,
        rng: &mut SplitMix64,
        forced: Option<u32>,
    ) -> Result<(), SearchError> {
        self.path.clear();
        let mut at = 0;
        let mut created = NONE;
        let value = loop {
            self.path.push(at);
            if let Kind::Over(payoff) = self.tree[at].kind {
                break f64::from(payoff);
            }
            if !self.tree[at].expanded {
                self.expand(game, at)?;
            }
            let step = match forced {
                Some(option) if at == 0 => self.step_forced(game, eval, option)?,
                _ if self.guided() => self.step_guided(game, eval, rng, at)?,
                _ => self.step(game, eval, rng, at)?,
            };
            match step {
                Step::Into(child) => at = child,
                Step::New(child, value) => {
                    self.path.push(child);
                    created = child;
                    break value;
                }
            }
        };
        self.back_up(value, created);
        Ok(())
    }

    /// Sets up the vertex's options: a move's actions, or the tallies of a joint pick where both choose.
    fn expand(&mut self, game: &G, at: usize) -> Result<(), SearchError> {
        let vertex = &mut self.tree[at];
        match vertex.kind {
            Kind::Move(_) => {
                game.actions(&vertex.state, &mut self.listed);
                if self.listed.is_empty() {
                    return Err(SearchError::NoActions);
                }
                vertex.data = self.actions.len();
                vertex.options = u32::try_from(self.listed.len()).unwrap_or(u32::MAX);
                self.actions.extend_from_slice(&self.listed);
            }
            Kind::Pick(_, n) => vertex.options = n,
            Kind::Pair(counts) => {
                vertex.data = self.tables.len();
                self.tables.resize(vertex.data + table_len(counts), 0.0);
            }
            Kind::Over(_) => {}
        }
        vertex.expanded = true;
        Ok(())
    }

    /// One step down from the expanded vertex `at`: a new child for its next untried option, or the child
    /// its rule chooses.
    fn step<E: Evaluator<G>>(
        &mut self,
        game: &G,
        eval: &mut E,
        rng: &mut SplitMix64,
        at: usize,
    ) -> Result<Step, SearchError> {
        let (kind, created, options) = {
            let vertex = &self.tree[at];
            (vertex.kind, vertex.created, vertex.options)
        };
        match kind {
            Kind::Move(player) => {
                if created < options {
                    return self.create(game, eval, at, [created, 0]);
                }
                Ok(Step::Into(self.puct(at, player)))
            }
            Kind::Pick(player, _) => {
                if created < options {
                    return self.create(game, eval, at, [created, 0]);
                }
                // The game's filter has the last word on PUCT's choice (design-v3-diogenes-v0.2 D2).
                // Every option has a child by now; one past the count has none, and stops the search.
                let chosen = self.puct(at, player);
                let option = self.tree[chosen].option[0];
                let picked = self.filter(game, at, player, option);
                if picked == option {
                    return Ok(Step::Into(chosen));
                }
                self.children(at)
                    .find(|&child| self.tree[child].option == [picked, 0])
                    .map(Step::Into)
                    .ok_or(SearchError::Filter)
            }
            Kind::Pair([n0, n1]) => {
                let combinations = u64::from(n0) * u64::from(n1);
                let table = combinations <= u64::from(self.settings.table_limit);
                if table && u64::from(created) < combinations {
                    // Every combination is tried once, row by row, before any is tried twice.
                    let next = [created / n1, created % n1];
                    return self.create(game, eval, at, next);
                }
                let drawn = self.draw_picks(at, [n0, n1], rng);
                // The game's filter has the last word on each player's draw (design-v3-diogenes-v0.2 D2).
                let picks = [
                    self.filter(game, at, Player::First, drawn[0]),
                    self.filter(game, at, Player::Second, drawn[1]),
                ];
                if picks[0] >= n0 || picks[1] >= n1 {
                    return Err(SearchError::Filter);
                }
                let found = self.children(at).find(|&child| self.tree[child].option == picks);
                match found {
                    Some(child) => Ok(Step::Into(child)),
                    None => self.create(game, eval, at, picks),
                }
            }
            Kind::Over(_) => Ok(Step::Into(at)),
        }
    }

    /// The first step of a simulation a Gumbel root forces through `option` (design-gumbel 1.2): into its
    /// child, or a new child for it.
    fn step_forced<E: Evaluator<G>>(
        &mut self,
        game: &G,
        eval: &mut E,
        option: u32,
    ) -> Result<Step, SearchError> {
        let root = &self.tree[0];
        if !matches!(root.kind, Kind::Move(_) | Kind::Pick(..)) || option >= root.options {
            return Err(SearchError::Refused);
        }
        let edge = root.edges + index(option);
        match self.links.get(edge) {
            Some(&child) if child != NONE => Ok(Step::Into(child)),
            _ => self.create(game, eval, 0, [option, 0]),
        }
    }

    /// One step down from the expanded vertex `at` where a network guides the search (design-achilles
    /// 1.4): where one player chooses, into the child of the option the rule takes, PUCT's or the Gumbel
    /// interior rule's below the root (design-gumbel 1.5), or a new child for it; anywhere else, the same
    /// step as Diogenes'.
    fn step_guided<E: Evaluator<G>>(
        &mut self,
        game: &G,
        eval: &mut E,
        rng: &mut SplitMix64,
        at: usize,
    ) -> Result<Step, SearchError> {
        let (Kind::Move(player) | Kind::Pick(player, _)) = self.tree[at].kind else {
            return self.step(game, eval, rng, at);
        };
        let option = if at != 0 && self.settings.interior == InteriorRule::Gumbel {
            self.choose_lagging(at, player)
        } else {
            self.choose(at, player)
        };
        let edge = self.tree[at].edges + index(option);
        match self.links.get(edge) {
            Some(&child) if child != NONE => Ok(Step::Into(child)),
            _ => self.create(game, eval, at, [option, 0]),
        }
    }

    /// Creates the child of `at` for `option`, values it, and links it after its siblings.
    fn create<E: Evaluator<G>>(
        &mut self,
        game: &G,
        eval: &mut E,
        at: usize,
        option: [u32; 2],
    ) -> Result<Step, SearchError> {
        let guided = self.guided();
        let vertex = &self.tree[at];
        let chooses = matches!(vertex.kind, Kind::Move(_) | Kind::Pick(..));
        let next = match vertex.kind {
            Kind::Move(_) => {
                let action = self.actions.get(vertex.data + index(option[0])).copied();
                action.and_then(|a| game.play(&vertex.state, a))
            }
            Kind::Pick(Player::First, _) | Kind::Pair(_) => game.play_joint(&vertex.state, option),
            Kind::Pick(Player::Second, _) => game.play_joint(&vertex.state, [0, option[0]]),
            Kind::Over(_) => None,
        };
        let next = next.ok_or(SearchError::Refused)?;
        let kind = Kind::of(game.node(&next))?;
        // Where a network guides the search, a new position where one player chooses gets its value and its
        // priors in one call (design-achilles M1).
        let consulted = guided && matches!(kind, Kind::Move(_) | Kind::Pick(..));
        let value = match kind {
            Kind::Over(payoff) => f64::from(payoff),
            _ if consulted => self.consult(game, eval, &next, kind)?,
            _ => f64::from(eval.value(game, &next)),
        };
        let child = self.tree.len();
        let mut vertex = Vertex::new(next, kind, option);
        vertex.net_value = value;
        self.tree.push(vertex);
        if consulted {
            self.settle(child);
        }
        let parent = &mut self.tree[at];
        let last = parent.last;
        parent.last = child;
        parent.created += 1;
        let edge = parent.edges + index(option[0]);
        if last == NONE {
            parent.first = child;
        } else {
            self.tree[last].next = child;
        }
        if guided
            && chooses
            && let Some(link) = self.links.get_mut(edge)
        {
            *link = child;
        }
        Ok(Step::New(child, value))
    }

    /// The game's pick filter's answer for `player`'s `option` at the joint pick `at`, asked the first time
    /// and remembered: the vertex's position never changes, so neither does the answer
    /// (design-v3-diogenes-v0.2 M5). The vertex's answers are laid out the first time it asks.
    fn filter(&mut self, game: &G, at: usize, player: Player, option: u32) -> u32 {
        let vertex = &self.tree[at];
        // The player's options, where its answers start among the vertex's, and how many the vertex has:
        // where both choose, the first player's come first.
        let (count, offset, width) = match (vertex.kind, player) {
            (Kind::Pick(_, n), _) => (n, 0, n),
            (Kind::Pair([n0, n1]), Player::First) => (n0, 0, n0.saturating_add(n1)),
            (Kind::Pair([n0, n1]), Player::Second) => (n1, n0, n0.saturating_add(n1)),
            (Kind::Move(_) | Kind::Over(_), _) => (0, 0, 0),
        };
        if option >= count {
            // Nothing to remember: the search's rule never gives such an option.
            return game.filter_pick(&vertex.state, player, option);
        }
        if vertex.answers == NO_ANSWERS {
            let start = self.answers.len();
            match u32::try_from(start) {
                Ok(first) if first != NO_ANSWERS => self.tree[at].answers = first,
                // Past four billion answers, which no search's budget reaches: asked, not remembered.
                _ => return game.filter_pick(&vertex.state, player, option),
            }
            self.answers.resize(start + index(width), UNASKED);
        }
        let slot = index(self.tree[at].answers) + index(offset) + index(option);
        match self.answers.get(slot) {
            Some(&UNASKED) | None => {
                let answer = game.filter_pick(&self.tree[at].state, player, option);
                if let Some(remembered) = self.answers.get_mut(slot) {
                    *remembered = answer;
                }
                answer
            }
            Some(&answer) => answer,
        }
    }

    /// Whether a network guides the search: a first-play value in place of Diogenes' untried-first rule.
    const fn guided(&self) -> bool {
        !matches!(self.settings.first_play, FirstPlay::Untried)
    }

    /// Where a network guides the search: the value of the new position `s`, where one player chooses, and
    /// its priors, from one call to the evaluator (design-achilles M1). A move's actions are left in
    /// `listed`, and the priors in `hunches`, checked and scaled to sum to 1, for `settle`.
    fn consult<E: Evaluator<G>>(
        &mut self,
        game: &G,
        eval: &mut E,
        s: &G::State,
        kind: Kind,
    ) -> Result<f64, SearchError> {
        let (value, count) = match kind {
            Kind::Move(player) => {
                game.actions(s, &mut self.listed);
                if self.listed.is_empty() {
                    return Err(SearchError::NoActions);
                }
                let choices = Choices::Actions(player, &self.listed);
                (eval.evaluate(game, s, choices, &mut self.hunches), self.listed.len())
            }
            Kind::Pick(player, n) => {
                (eval.evaluate(game, s, Choices::Picks(player, n), &mut self.hunches), index(n))
            }
            Kind::Pair(_) | Kind::Over(_) => return Ok(f64::from(eval.value(game, s))),
        };
        normalise(&mut self.hunches, count)?;
        Ok(f64::from(value))
    }

    /// Records at the vertex `at` what `consult` left for it: a move's actions, and each option's prior,
    /// every option untried.
    fn settle(&mut self, at: usize) {
        let Search { tree, actions, listed, priors, links, hunches, .. } = self;
        let vertex = &mut tree[at];
        if let Kind::Move(_) = vertex.kind {
            vertex.data = actions.len();
            actions.extend_from_slice(listed);
        }
        vertex.options = u32::try_from(hunches.len()).unwrap_or(u32::MAX);
        vertex.edges = priors.len();
        priors.extend_from_slice(hunches);
        links.resize(links.len() + hunches.len(), NONE);
        vertex.expanded = true;
    }

    /// The Gumbel root (design-gumbel 1.1 to 1.3): the candidates, a sample without replacement from the
    /// priors by Gumbel-top-k, or the most likely without noise; sequential halving over them, each
    /// simulation forced through its candidate's child and free below; then the finalist, who gets the
    /// simulations the plan's rounding leaves over.
    fn gumbel_root<E: Evaluator<G>>(
        &mut self,
        game: &G,
        eval: &mut E,
        rng: &mut SplitMix64,
    ) -> Result<(), SearchError> {
        let g = self.settings.gumbel;
        let (player, span) = {
            let root = &self.tree[0];
            let (Kind::Move(player) | Kind::Pick(player, _)) = root.kind else { return Ok(()) };
            (player, root.edges..root.edges + index(root.options))
        };
        self.logits.clear();
        self.logits.extend(self.priors.get(span).unwrap_or(&[]).iter().map(|&p| p.max(FLOOR).ln()));
        self.gumbels.clear();
        for _ in 0..self.logits.len() {
            self.gumbels.push(if g.noise { gumbel(rng.next_f64()) } else { 0.0 });
        }
        let scores: Vec<f64> = self.logits.iter().zip(&self.gumbels).map(|(l, d)| l + d).collect();
        let m = index(g.candidates).clamp(1, scores.len().max(1));
        self.candidates.clear();
        self.candidates.extend(top_k(&scores, m).into_iter().filter_map(|i| u32::try_from(i).ok()));
        for (remaining, each) in halving_plan(self.settings.simulations, self.candidates.len()) {
            self.candidates.truncate(remaining);
            for i in 0..self.candidates.len() {
                let option = self.candidates[i];
                for _ in 0..each {
                    self.simulate(game, eval, rng, Some(option))?;
                    self.spent += 1;
                }
            }
            self.rank_candidates(player);
        }
        self.candidates.truncate(1);
        let finalist = self.candidates.first().copied();
        if let Some(option) = finalist {
            while self.spent < self.settings.simulations {
                self.simulate(game, eval, rng, Some(option))?;
                self.spent += 1;
            }
        }
        self.finalist = finalist;
        Ok(())
    }

    /// Sorts the root's candidates by `g + log-prior + σ(q̂)` to `player`, the best first and the lower
    /// option among equals (design-gumbel 1.2), q̂ being the candidate's child's mean, or the root's own
    /// value while it is unvisited.
    fn rank_candidates(&mut self, player: Player) {
        let g = self.settings.gumbel;
        let sign = sign_of(player);
        let max_visits =
            self.candidates.iter().map(|&o| self.root_child(o).map_or(0, |c| c.visits)).max();
        let net_value = self.tree.first().map_or(0.0, |root| root.net_value);
        self.ranks.clear();
        for &option in &self.candidates {
            let q = match self.root_child(option) {
                Some(child) if child.visits > 0 => sign * child.mean(),
                _ => sign * net_value,
            };
            let i = index(option);
            let score = self.gumbels.get(i).copied().unwrap_or(0.0)
                + self.logits.get(i).copied().unwrap_or(0.0)
                + g.sigma(max_visits.unwrap_or(0), q);
            self.ranks.push((score, option));
        }
        self.ranks.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        self.candidates.clear();
        self.candidates.extend(self.ranks.iter().map(|&(_, option)| option));
    }

    /// The option the Gumbel interior rule takes at `at`, where `player` chooses (design-gumbel 1.5).
    fn choose_lagging(&mut self, at: usize, player: Player) -> u32 {
        self.improved_at(at, player);
        u32::try_from(lagging(&self.policy.improved, &self.policy.counts)).unwrap_or(0)
    }

    /// The improved policy at `at` for `player`, into the search's working space (design-gumbel 1.4).
    fn improved_at(&mut self, at: usize, player: Player) {
        let Search { settings, tree, priors, links, policy, .. } = self;
        improve(settings, tree, priors, links, at, player, policy);
    }

    /// `weigh` under the Gumbel rules: each option's prior, visits, value, σ and the rule's score, and the
    /// option the rule takes.
    fn weigh_gumbel(&self, at: usize, player: Player, out: &mut Vec<Weighed>) -> Option<u32> {
        let mut scratch = Policy::default();
        improve(&self.settings, &self.tree, &self.priors, &self.links, at, player, &mut scratch);
        let vertex = self.tree.get(at)?;
        let span = vertex.edges..vertex.edges + index(vertex.options);
        let (priors, links) = (self.priors.get(span.clone())?, self.links.get(span)?);
        let g = self.settings.gumbel;
        let max_visits = scratch.counts.iter().copied().max().unwrap_or(0);
        let total = f64::from(scratch.counts.iter().sum::<u32>()) + 1.0;
        for i in 0..priors.len().min(scratch.improved.len()) {
            let bonus = g.sigma(max_visits, scratch.completed[i]);
            let score = if at == 0 {
                self.gumbels.get(i).copied().unwrap_or(0.0) + scratch.logits[i] + bonus
            } else {
                scratch.improved[i] - f64::from(scratch.counts[i]) / total
            };
            let child = (links[i] != NONE).then_some(links[i]);
            out.push(Weighed {
                prior: priors[i],
                visits: scratch.counts[i],
                value: scratch.values[i],
                bonus,
                score,
                child,
            });
        }
        if at == 0 {
            self.finalist
        } else {
            u32::try_from(lagging(&scratch.improved, &scratch.counts)).ok()
        }
    }

    /// The option a guided search takes at `at`, where `player` chooses (design-achilles 1.4): the best
    /// score, then the stronger prior, then the lowest option (M2).
    fn choose(&self, at: usize, player: Player) -> u32 {
        let mut best: Option<(u32, Weighed)> = None;
        self.each_guided(at, player, |option, weighed| {
            let better = best.is_none_or(|(_, b)| match weighed.score.total_cmp(&b.score) {
                Ordering::Greater => true,
                Ordering::Equal => weighed.prior > b.prior,
                Ordering::Less => false,
            });
            if better {
                best = Some((option, weighed));
            }
        });
        best.map_or(0, |(option, _)| option)
    }

    /// Each option at the guided vertex `at`, where `player` chooses, in option order, as the search weighs
    /// it now (design-achilles 1.4).
    fn each_guided(&self, at: usize, player: Player, mut each: impl FnMut(u32, Weighed)) {
        let vertex = &self.tree[at];
        let span = vertex.edges..vertex.edges + index(vertex.options);
        let (Some(priors), Some(links)) = (self.priors.get(span.clone()), self.links.get(span))
        else {
            return;
        };
        let parent = f64::from(vertex.visits);
        let Settings { c_init, c_base, first_play, .. } = self.settings;
        let scale = (c_init + ((parent + c_base + 1.0) / c_base).ln()) * parent.sqrt();
        let sign = match player {
            Player::First => 1.0,
            Player::Second => -1.0,
        };
        let untried = match first_play {
            FirstPlay::Fixed(value) => value,
            FirstPlay::Reduced(reduction) => {
                let tried: f64 = priors
                    .iter()
                    .zip(links)
                    .filter(|&(_, &child)| child != NONE)
                    .map(|(prior, _)| prior)
                    .sum();
                sign * vertex.mean() - reduction * tried.sqrt()
            }
            FirstPlay::Untried => f64::INFINITY,
        };
        for (option, (&prior, &child)) in (0u32..).zip(priors.iter().zip(links)) {
            let (value, visits) = match self.tree.get(child) {
                Some(c) => (Some(sign * c.mean()), c.visits),
                None => (None, 0),
            };
            let bonus = scale * prior / (1.0 + f64::from(visits));
            let score = value.unwrap_or(untried) + bonus;
            let child = (child != NONE).then_some(child);
            each(option, Weighed { prior, visits, value, bonus, score, child });
        }
    }

    /// The child of `at` with the best PUCT score for `player` (design-diogenes 1.3): its value to the
    /// player, plus `c(N) · (1/n) · √N / (1 + visits)`. The first child among equals.
    fn puct(&self, at: usize, player: Player) -> usize {
        let vertex = &self.tree[at];
        let parent = f64::from(vertex.visits);
        let Settings { c_init, c_base, .. } = self.settings;
        let c = c_init + ((parent + c_base + 1.0) / c_base).ln();
        let scale = c / f64::from(vertex.options.max(1)) * parent.sqrt();
        let mut best = (vertex.first, f64::NEG_INFINITY);
        for child in self.children(at) {
            let child_vertex = &self.tree[child];
            let mine = match player {
                Player::First => child_vertex.mean(),
                Player::Second => -child_vertex.mean(),
            };
            let score = mine + scale / (1.0 + f64::from(child_vertex.visits));
            if score > best.1 {
                best = (child, score);
            }
        }
        best.0
    }

    /// Both players' picks at the joint pick `at`, each drawn from its current mix with the even share
    /// blended in, the first player's first.
    fn draw_picks(&mut self, at: usize, [n0, n1]: [u32; 2], rng: &mut SplitMix64) -> [u32; 2] {
        let data = self.tree[at].data;
        let share = self.settings.even_share;
        let (n0, n1) = (index(n0), index(n1));
        let mut picks = [0; 2];
        for (pick, (start, n)) in picks.iter_mut().zip([(0, n0), (n0, n1)]) {
            self.scratch.clear();
            self.scratch.resize(n, 0.0);
            if let Some(tallies) = self.tables.get(data + start..data + start + n) {
                current_mix(tallies, &mut self.scratch);
            }
            with_share(&mut self.scratch, share);
            *pick = u32::try_from(draw(&self.scratch, rng.next_f64())).unwrap_or(0);
        }
        picks
    }

    /// Passes `value` up the current simulation's path, from its end to the root. `created` is the vertex
    /// this simulation added, if any.
    fn back_up(&mut self, value: f64, created: usize) {
        let mut passed = value;
        for i in (0..self.path.len()).rev() {
            let at = self.path[i];
            let mut sampled = false;
            // A joint pick where both choose plays a round only when the walk went through it to a child.
            // The vertex this simulation created has none, and no tallies yet: it keeps its own value.
            if let (Kind::Pair(counts), Some(&child)) = (self.tree[at].kind, self.path.get(i + 1)) {
                let combinations = u64::from(counts[0]) * u64::from(counts[1]);
                if combinations > u64::from(self.settings.table_limit) {
                    let picks = self.tree[child].option;
                    self.sampled_round(at, counts, picks, passed);
                    sampled = true;
                } else if child != created {
                    // The table version, once every combination has been tried: from here up, the value
                    // is the table's under the average mixes.
                    passed = self.table_round(at, counts);
                }
            }
            let vertex = &mut self.tree[at];
            vertex.visits += 1;
            vertex.total += passed;
            if sampled {
                // The sampled version passes up its own mean, not the one value that came up (Lisý et
                // al.'s SM-MCTS-A): far less noise over several rounds of picks.
                passed = vertex.mean();
            }
        }
    }

    /// One round of regret matching+ on the table of the joint pick `at` (design-diogenes 1.3), from its
    /// children's current values; returns the table's value under the average mixes.
    fn table_round(&mut self, at: usize, [n0, n1]: [u32; 2]) -> f64 {
        let (rows, columns) = (index(n0), index(n1));
        let Search { tree, tables, scratch, .. } = self;
        let data = tree[at].data;
        // The table in row-major order: the children were created in exactly that order.
        scratch.clear();
        let mut child = tree[at].first;
        while child != NONE {
            scratch.push(tree[child].mean());
            child = tree[child].next;
        }
        let cells = rows * columns;
        scratch.resize(cells + 2 * (rows + columns), 0.0);
        let (table, rest) = scratch.split_at_mut(cells);
        let (mix0, rest) = rest.split_at_mut(rows);
        let (mix1, rest) = rest.split_at_mut(columns);
        let (against0, against1) = rest.split_at_mut(rows);
        let Some(tallies) = tables.get_mut(data..data + table_len([n0, n1])) else { return 0.0 };
        let (regret0, rest) = tallies.split_at_mut(rows);
        let (regret1, rest) = rest.split_at_mut(columns);
        let (average0, rest) = rest.split_at_mut(rows);
        let (average1, round) = rest.split_at_mut(columns);
        current_mix(regret0, mix0);
        current_mix(regret1, mix1);
        // Each option's value against the other player's current mix, and the current mixes' value.
        for (slot, row) in against0.iter_mut().zip(table.chunks(columns)) {
            *slot = row.iter().zip(mix1.iter()).map(|(cell, chance)| cell * chance).sum();
        }
        for (column, slot) in against1.iter_mut().enumerate() {
            *slot = table
                .chunks(columns)
                .zip(mix0.iter())
                .map(|(row, chance)| chance * row[column])
                .sum();
        }
        let current: f64 =
            mix0.iter().zip(against0.iter()).map(|(chance, gain)| chance * gain).sum();
        // The first player wants a high value and the second a low one; tallies stay at 0 or above.
        for (regret, gain) in regret0.iter_mut().zip(against0.iter()) {
            *regret = (*regret + gain - current).max(0.0);
        }
        for (regret, gain) in regret1.iter_mut().zip(against1.iter()) {
            *regret = (*regret + current - gain).max(0.0);
        }
        // Round t weighs t in the average.
        round[0] += 1.0;
        let weight = round[0];
        for (average, chance) in average0.iter_mut().zip(mix0.iter()) {
            *average += weight * chance;
        }
        for (average, chance) in average1.iter_mut().zip(mix1.iter()) {
            *average += weight * chance;
        }
        let (sum0, sum1): (f64, f64) = (average0.iter().sum(), average1.iter().sum());
        table
            .chunks(columns)
            .zip(average0.iter())
            .map(|(row, weight0)| {
                let row_value: f64 =
                    row.iter().zip(average1.iter()).map(|(cell, weight1)| weight1 * cell).sum();
                weight0 / sum0 * (row_value / sum1)
            })
            .sum()
    }

    /// One round of sampled regret matching at the joint pick `at` (design-diogenes 1.3), after the
    /// simulation went down `picks` and brought back `value`: each option's reward is estimated from the
    /// one played, scaled by how unlikely it was.
    fn sampled_round(&mut self, at: usize, [n0, n1]: [u32; 2], picks: [u32; 2], value: f64) {
        let (rows, columns) = (index(n0), index(n1));
        let share = self.settings.even_share;
        let Search { tree, tables, scratch, .. } = self;
        let data = tree[at].data;
        let Some(tallies) = tables.get_mut(data..data + table_len([n0, n1])) else { return };
        let (regret0, rest) = tallies.split_at_mut(rows);
        let (regret1, rest) = rest.split_at_mut(columns);
        let (average0, rest) = rest.split_at_mut(rows);
        let (average1, round) = rest.split_at_mut(columns);
        // Rewards from 0 to 1: the first player's, and the second's.
        let reward = f64::midpoint(value, 1.0);
        for (regrets, average, pick, gain) in
            [(regret0, average0, picks[0], reward), (regret1, average1, picks[1], 1.0 - reward)]
        {
            scratch.clear();
            scratch.resize(regrets.len(), 0.0);
            current_mix(regrets, scratch);
            for (slot, chance) in average.iter_mut().zip(scratch.iter()) {
                *slot += chance;
            }
            let played = index(pick);
            let mut chance = scratch.get(played).copied().unwrap_or(0.0);
            #[expect(clippy::cast_precision_loss, reason = "a count of options is far below 2⁵³")]
            let even = share / regrets.len().max(1) as f64;
            chance = (1.0 - share) * chance + even;
            for (option, regret) in regrets.iter_mut().enumerate() {
                let estimate = if option == played && chance > 0.0 { gain / chance } else { 0.0 };
                *regret += estimate - gain;
            }
        }
        round[0] += 1.0;
    }
}

/// A mean of values between −1 and 1, as the f32 the game's payoffs use.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a value between −1 and 1 rounds to the nearest f32"
)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// Drops every option of `mix` weighing under `threshold` and scales the rest back to 1 (design-diogenes
/// M2). If none reaches the threshold, only the heaviest remains, the first among equals.
pub fn purify(mix: &mut [f64], threshold: f64) {
    let kept: f64 = mix.iter().filter(|&&w| w >= threshold).sum();
    if kept > 0.0 {
        for w in mix.iter_mut() {
            *w = if *w >= threshold { *w / kept } else { 0.0 };
        }
        return;
    }
    let mut heaviest = 0;
    for (i, &w) in mix.iter().enumerate() {
        if w > mix[heaviest] {
            heaviest = i;
        }
    }
    for (i, w) in mix.iter_mut().enumerate() {
        *w = if i == heaviest { 1.0 } else { 0.0 };
    }
}

/// The option `u`, from 0 up to 1, draws from `mix`: the first whose running sum passes `u` times the
/// mix's total. When rounding leaves `u` past the end, the last option with any weight; 0 for a mix with
/// no weight at all.
pub fn draw(mix: &[f64], u: f64) -> usize {
    let target = u * mix.iter().sum::<f64>();
    let mut running = 0.0;
    let mut last = 0;
    for (i, &w) in mix.iter().enumerate() {
        if w > 0.0 {
            last = i;
            running += w;
            if running > target {
                return i;
            }
        }
    }
    last
}
