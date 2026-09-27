//! The search (spec 6.8, design-diogenes 1): Monte Carlo tree search over any [`Game`], with PUCT where
//! one player chooses and regret matching+ where both pick blind.
//!
//! Each simulation walks down the tree from the root, adds one new position, values it, and passes the
//! value back up. Where one player chooses, the walk tries every option once and then takes the option
//! with the best PUCT score. Where both pick blind, it tries every combination once; after that each visit
//! draws the combination to refine from both players' mixes, and on the way back up plays a round of
//! regret matching+ on the table of the children's values. A joint pick passes up the table's value under
//! the average mixes, so the share of even picks never drags it toward the average of all combinations.

use crate::game::{Game, Node, Player};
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
}

impl Default for Settings {
    /// 3,000 simulations, AlphaZero's `c_init` of 1.25 and `c_base` of 19,652, a tenth of even picks, and
    /// tables of up to 64 combinations. The budget and `c_init` are the acceptance sweep's choice
    /// (design-diogenes 5): the smallest budget that won all 40 of its games against the one-move player.
    fn default() -> Settings {
        Settings {
            simulations: 3_000,
            c_init: 1.25,
            c_base: 19_652.0,
            even_share: 0.1,
            table_limit: 64,
        }
    }
}

/// A guess at the value of a position the search sees no further than (design-diogenes D1).
pub trait Evaluator<G: Game> {
    /// The first player's value of `s`, a position that is not over, between −1 and 1.
    fn value(&mut self, game: &G, s: &G::State) -> f32;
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
}

/// What decides at the root of a search.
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
        }
    }

    /// The mean of the values passed up through it, to the first player.
    fn mean(&self) -> f64 {
        self.total / f64::from(self.visits.max(1))
    }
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
    /// Simulations run by the last search.
    spent: u32,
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
            spent: 0,
        }
    }

    /// The settings.
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Searches from `root` for the settings' simulations, valuing new positions with `eval` and drawing
    /// joint picks with `rng`. A finished root needs no simulation. Each run builds a fresh tree.
    ///
    /// # Errors
    /// The game broke its contract: a move listed no actions, a joint pick offered a player no options,
    /// or the game refused an action or a pick it offered. The search stops where it was.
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
        self.spent = 0;
        let kind = Kind::of(game.node(root))?;
        self.tree.push(Vertex::new(*root, kind, [0, 0]));
        if matches!(kind, Kind::Over(_)) {
            return Ok(());
        }
        while self.spent < self.settings.simulations {
            self.simulate(game, eval, rng)?;
            self.spent += 1;
        }
        Ok(())
    }

    /// What decides at the root, or `None` before the first run.
    pub fn root(&self) -> Option<Root> {
        self.tree.first().map(|root| match root.kind {
            Kind::Over(payoff) => Root::Over(payoff),
            Kind::Move(player) => Root::Move(player),
            Kind::Pick(player, _) => Root::Pick(player),
            Kind::Pair(counts) => Root::Pair(counts),
        })
    }

    /// The simulations the last run spent.
    pub const fn simulations(&self) -> u32 {
        self.spent
    }

    /// The vertices in the tree: at most one a simulation, plus the root.
    pub fn nodes(&self) -> usize {
        self.tree.len()
    }

    /// The root's value to the first player: its payoff if the game is over, otherwise the mean of the
    /// values passed up through it, or 0 before any simulation.
    pub fn value(&self) -> f32 {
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
    /// options, many share the most visits (design-diogenes M5).
    pub fn best(&self) -> Option<u32> {
        let root = self.tree.first()?;
        let (Kind::Move(player) | Kind::Pick(player, _)) = root.kind else { return None };
        let mut best: Option<(u32, f64, u32)> = None;
        for child in self.children(0) {
            let vertex = &self.tree[child];
            let value = match player {
                Player::First => vertex.mean(),
                Player::Second => -vertex.mean(),
            };
            let better = best.is_none_or(|(visits, best_value, _)| {
                vertex.visits > visits || (vertex.visits == visits && value > best_value)
            });
            if better {
                best = Some((vertex.visits, value, vertex.option[0]));
            }
        }
        best.map(|(_, _, option)| option)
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

    /// The children of the vertex `at`, in the order they were created.
    fn children(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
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

    /// One simulation: down the tree to a new position or a finished game, then its value back up.
    fn simulate<E: Evaluator<G>>(
        &mut self,
        game: &G,
        eval: &mut E,
        rng: &mut SplitMix64,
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
            match self.step(game, eval, rng, at)? {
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
            Kind::Move(player) | Kind::Pick(player, _) => {
                if created < options {
                    return self.create(game, eval, at, [created, 0]);
                }
                Ok(Step::Into(self.puct(at, player)))
            }
            Kind::Pair([n0, n1]) => {
                let combinations = u64::from(n0) * u64::from(n1);
                let table = combinations <= u64::from(self.settings.table_limit);
                if table && u64::from(created) < combinations {
                    // Every combination is tried once, row by row, before any is tried twice.
                    let next = [created / n1, created % n1];
                    return self.create(game, eval, at, next);
                }
                let picks = self.draw_picks(at, [n0, n1], rng);
                let found = self.children(at).find(|&child| self.tree[child].option == picks);
                match found {
                    Some(child) => Ok(Step::Into(child)),
                    None => self.create(game, eval, at, picks),
                }
            }
            Kind::Over(_) => Ok(Step::Into(at)),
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
        let vertex = &self.tree[at];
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
        let value = match kind {
            Kind::Over(payoff) => f64::from(payoff),
            _ => f64::from(eval.value(game, &next)),
        };
        let child = self.tree.len();
        self.tree.push(Vertex::new(next, kind, option));
        let parent = &mut self.tree[at];
        let last = parent.last;
        parent.last = child;
        parent.created += 1;
        if last == NONE {
            parent.first = child;
        } else {
            self.tree[last].next = child;
        }
        Ok(Step::New(child, value))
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
