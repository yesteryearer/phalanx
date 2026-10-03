//! The sample store (design-achilles-v0.1 M4, 4.3, 4.4): the positions of recent self-play games with
//! everything each teaches, and training batches drawn from them, each position in a symmetry drawn at
//! random.

use std::collections::VecDeque;

use phalanx_core::{Action, Phase, Ruleset, Side, State, Sym, Symmetric, Tile};
use phalanx_search::SplitMix64;

use crate::encode::{GLOBALS, TILE_FEATURES, Triple, encode, slot, triples, view};
use crate::record::{Decision, GameRecord, Lesson, RecordError};

/// How the window of positions that training draws from grows (KataGo, appendix C): every position
/// while fewer than `start` have been recorded, and then the last `start · (1 + β((n / start)^α − 1) /
/// α)` of the n recorded, at most `most`. The curve is n^α rescaled to pass through `start` with slope β
/// there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// The positions kept before the window starts to lag: KataGo's 250,000, and 50,000 here.
    pub start: usize,
    /// The power it grows by, above 0: 0.75.
    pub alpha: f64,
    /// Its slope where it starts to lag: 0.4.
    pub beta: f64,
    /// The most it keeps: 2,000,000.
    pub most: usize,
}

impl Window {
    /// The first run's window (design-achilles-v0.1 4.4): from 50,000 positions, with KataGo's α and β, up
    /// to 2,000,000.
    pub const fn baseline() -> Window {
        Window { start: 50_000, alpha: 0.75, beta: 0.4, most: 2_000_000 }
    }

    /// The window's size once `total` positions have been recorded.
    pub fn size(&self, total: usize) -> usize {
        if total <= self.start {
            return total.min(self.most);
        }
        #[expect(clippy::cast_precision_loss, reason = "counts of positions are far below 2⁵³")]
        let (n, c) = (total as f64, self.start as f64);
        let grown = c * (1.0 + self.beta * ((n / c).powf(self.alpha) - 1.0) / self.alpha);
        // Allowed rather than expected: clippy may see that the value is not negative.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a size between start and total, truncated"
        )]
        let size = grown.max(0.0) as usize;
        size.min(total).min(self.most)
    }
}

/// A stored position and everything it teaches (design-achilles-v0.1 4.3).
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    /// The position.
    pub state: State,
    /// What its search taught.
    pub lesson: Lesson,
    /// The game's winner, or `None` for a draw.
    pub winner: Option<Side>,
    /// Whether the game ended by the rules. After a resignation the side questions have no answers.
    pub by_rules: bool,
    /// Each side's points at the end, Athens' first.
    pub points: [u8; 2],
    /// Each side's pieces at the end, Athens' first.
    pub pieces: [u8; 2],
    /// The turn the game ended on.
    pub turns: u16,
    /// Each piece on the board, and whether it is still on it at the end.
    pub survivors: Vec<(Tile, bool)>,
    /// At a move, the next action, which is the other side's: `None` if the game ended first.
    pub reply: Option<Action>,
}

/// Training arrays for a batch of stored positions (design-achilles-v0.1 4.3), row by row: each row is a
/// position in its view, and "own" is its side to act.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrainingBatch {
    /// The rows.
    pub rows: usize,
    /// Each row's tiles' features.
    pub tiles: Vec<f32>,
    /// Each row's whole-board numbers.
    pub globals: Vec<f32>,
    /// Each row's lesson: 0 for a move, 1 for a pick where one side chooses, 2 where both do.
    pub kind: Vec<u8>,
    /// Each row's result for its side to act: 0 a win, 1 a draw, 2 a loss.
    pub value: Vec<u8>,
    /// The legal moves' slots of every move row, in the view.
    pub move_slots: Vec<u16>,
    /// The row each of those slots belongs to.
    pub move_rows: Vec<u32>,
    /// Each slot's share of its search's visits.
    pub move_targets: Vec<f32>,
    /// The strikers with two targets of every pick row, as triples in the view: at a pick where one side
    /// chooses its strikers, and where both do both sides'.
    pub picks: Vec<Triple>,
    /// The row each of those strikers belongs to.
    pub pick_rows: Vec<u32>,
    /// Each striker's chance of striking its first target: the share of its search's visits, or of its
    /// side's average mix, that send it there.
    pub pick_targets: Vec<f32>,
    /// 1 where the game ended by the rules, so the side questions have answers; 0 after a resignation.
    pub by_rules: Vec<f32>,
    /// Each row's own points at the end, then the other side's.
    pub points: Vec<u8>,
    /// Each row's own pieces at the end, then the other side's.
    pub pieces: Vec<u8>,
    /// Each row's turns left to the end, over twice the round limit.
    pub turns_left: Vec<f32>,
    /// For each row's tiles in the view: 1 where the piece standing there is still on the board at the
    /// end, else 0.
    pub survival: Vec<f32>,
    /// For each row's tiles in the view: 1 where a piece stands, else 0.
    pub survival_mask: Vec<f32>,
    /// At a move row, the other side's next action's slot in the row's view; otherwise −1.
    pub reply: Vec<i32>,
}

/// The positions of recent self-play games (design-achilles-v0.1 M4, 4.4), oldest first, and a generator
/// for drawing batches from them.
#[derive(Clone, Debug)]
pub struct SampleStore {
    rules: Ruleset,
    window: Window,
    samples: VecDeque<Stored>,
    total: usize,
    games: usize,
    rng: SplitMix64,
}

/// A share as a training target.
#[expect(clippy::cast_possible_truncation, reason = "a share in [0, 1] rounds to the nearest f32")]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// Each chooser's chance of its first target, from the weights of its side's options: bit j of an option
/// sends the j-th chooser at its second target. `None` unless there are 2^k weights for k choosers, with
/// a positive total.
pub fn marginals(weights: &[f64], choosers: usize) -> Option<Vec<f32>> {
    let fits =
        u32::try_from(choosers).ok().and_then(|k| 1usize.checked_shl(k)) == Some(weights.len());
    let total: f64 = weights.iter().sum();
    if !fits || total <= 0.0 {
        return None;
    }
    Some(
        (0..choosers)
            .map(|j| {
                let first: f64 = weights
                    .iter()
                    .enumerate()
                    .filter(|(o, _)| (o >> j) & 1 == 0)
                    .map(|(_, w)| w)
                    .sum();
                narrow(first / total)
            })
            .collect(),
    )
}

impl SampleStore {
    /// An empty store under `rules`, whose window grows as `window` says, drawing batches with a
    /// generator seeded with `seed`.
    pub fn new(rules: Ruleset, window: Window, seed: u64) -> SampleStore {
        SampleStore {
            rules,
            window,
            samples: VecDeque::new(),
            total: 0,
            games: 0,
            rng: SplitMix64::new(seed),
        }
    }

    /// The rules its games are played under.
    pub const fn rules(&self) -> &Ruleset {
        &self.rules
    }

    /// The positions in the window.
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether the window is empty.
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Every position ever added, the window's or not.
    pub const fn total(&self) -> usize {
        self.total
    }

    /// Every game ever added.
    pub const fn games(&self) -> usize {
        self.games
    }

    /// The position `index` of the window, the oldest first.
    pub fn get(&self, index: usize) -> Option<&Stored> {
        self.samples.get(index)
    }

    /// The batch generator's state, to save.
    pub const fn rng_state(&self) -> u64 {
        self.rng.state()
    }

    /// Continues the batch generator from a saved state.
    pub fn set_rng_state(&mut self, state: u64) {
        self.rng = SplitMix64::from_state(state);
    }

    /// Adds a game's positions, each with its lessons (design-achilles-v0.1 3.3), then drops the oldest
    /// beyond the window. Returns how many it added.
    ///
    /// # Errors
    /// A record that does not replay under the store's rules, or whose sample lies past its end or does
    /// not fit its position. Nothing is added then.
    pub fn add(&mut self, record: &GameRecord) -> Result<usize, RecordError> {
        let replayed = record.replay(&self.rules)?;
        let last = replayed.states.last().copied().ok_or(RecordError::Malformed("game"))?;
        // A resigned game stops before the rules end it.
        let by_rules = last.outcome().is_some();
        let points = Side::BOTH.map(|side| last.points(side));
        let pieces =
            Side::BOTH.map(|side| u8::try_from(last.pieces(side).len()).unwrap_or(u8::MAX));
        let mut added = Vec::with_capacity(record.samples.len());
        for sample in &record.samples {
            let ply = usize::try_from(sample.ply).map_err(|_| RecordError::Malformed("ply"))?;
            let state = *replayed.states.get(ply).ok_or(RecordError::Malformed("ply"))?;
            let fits = if sample.lesson.is_move() {
                state.phase() == Phase::Move
            } else {
                state.phase() == Phase::Combat
            };
            if !fits {
                return Err(RecordError::Malformed("lesson"));
            }
            let survivors = Side::BOTH
                .iter()
                .flat_map(|&side| state.pieces(side))
                .map(|piece| (piece.tile, replayed.survives(ply, piece.tile).unwrap_or(false)))
                .collect();
            let reply = if sample.lesson.is_move() {
                record.decisions.iter().skip(ply + 1).find_map(|d| match d {
                    Decision::Action(action) => Some(*action),
                    Decision::Picks(_) => None,
                })
            } else {
                None
            };
            added.push(Stored {
                state,
                lesson: sample.lesson.clone(),
                winner: record.outcome.winner,
                by_rules,
                points,
                pieces,
                turns: record.turns,
                survivors,
                reply,
            });
        }
        let n = added.len();
        self.samples.extend(added);
        self.total += n;
        self.games += 1;
        let keep = self.window.size(self.total);
        while self.samples.len() > keep {
            self.samples.pop_front();
        }
        Ok(n)
    }

    /// A batch of `n` positions drawn uniformly from the window with the store's generator, each in a
    /// symmetry drawn uniformly from the twelve if `augment` (design-achilles-v0.1 4.4), else as it
    /// stands; for each row the generator draws its position, then its symmetry. Empty while the window
    /// is.
    pub fn batch(&mut self, n: usize, augment: bool, extras: bool) -> TrainingBatch {
        if self.samples.is_empty() {
            return TrainingBatch::default();
        }
        let len = u64::try_from(self.samples.len()).unwrap_or(u64::MAX);
        let mut picked = Vec::with_capacity(n);
        for _ in 0..n {
            let index = usize::try_from(self.rng.below(len)).unwrap_or(0);
            let g = if augment {
                Sym::ALL[usize::try_from(self.rng.below(12)).unwrap_or(0)]
            } else {
                Sym::IDENTITY
            };
            picked.push((index, g));
        }
        self.batch_of(&picked, extras)
    }

    /// The training arrays for the window's positions `picked`, each in its augmentation: the rows'
    /// views are each position's own view, then the augmentation. Positions past the window are skipped.
    pub fn batch_of(&self, picked: &[(usize, Sym)], extras: bool) -> TrainingBatch {
        let rules = &self.rules;
        let board = rules.board();
        let tiles = usize::from(board.tile_count());
        let last = 2.0 * f32::from(rules.params().round_limit);
        let mut out = TrainingBatch::default();
        for &(index, g) in picked {
            let Some(stored) = self.samples.get(index) else { continue };
            let row = u32::try_from(out.rows).unwrap_or(u32::MAX);
            let s = &stored.state;
            let own = s.to_act();
            let v = view(s, g);
            let start = out.tiles.len();
            out.tiles.resize(start + tiles * TILE_FEATURES, 0.0);
            let mut globals = [0.0; GLOBALS];
            encode(rules, s, v, extras, &mut out.tiles[start..], &mut globals);
            out.globals.extend_from_slice(&globals);
            out.value.push(match stored.winner {
                Some(winner) if winner == own => 0,
                None => 1,
                Some(_) => 2,
            });
            match &stored.lesson {
                Lesson::Move(visits) => {
                    out.kind.push(0);
                    let total: f64 = visits.iter().map(|&(_, n)| f64::from(n)).sum();
                    for &(action, n) in visits {
                        out.move_slots.push(slot(board, action, v));
                        out.move_rows.push(row);
                        out.move_targets.push(if total > 0.0 {
                            narrow(f64::from(n) / total)
                        } else {
                            0.0
                        });
                    }
                }
                Lesson::Pick { side, visits } => {
                    out.kind.push(1);
                    let weights: Vec<f64> = visits.iter().map(|&n| f64::from(n)).collect();
                    add_picks(rules, s, *side, v, &weights, row, &mut out);
                }
                Lesson::Blind(mixes) => {
                    out.kind.push(2);
                    for (side, weights) in Side::BOTH.into_iter().zip(mixes) {
                        add_picks(rules, s, side, v, weights, row, &mut out);
                    }
                }
                // Under the Gumbel rules the lesson is the improved policy itself (design-gumbel M5).
                Lesson::Improved(options) => {
                    out.kind.push(0);
                    for &(action, _, p) in options {
                        out.move_slots.push(slot(board, action, v));
                        out.move_rows.push(row);
                        out.move_targets.push(p);
                    }
                }
                Lesson::PickImproved { side, target, .. } => {
                    out.kind.push(1);
                    let weights: Vec<f64> = target.iter().map(|&p| f64::from(p)).collect();
                    add_picks(rules, s, *side, v, &weights, row, &mut out);
                }
            }
            out.by_rules.push(f32::from(u8::from(stored.by_rules)));
            let mine = usize::from(own == Side::Sparta);
            let theirs = 1 - mine;
            out.points.extend([stored.points[mine], stored.points[theirs]]);
            out.pieces.extend([stored.pieces[mine], stored.pieces[theirs]]);
            out.turns_left.push(f32::from(stored.turns.saturating_sub(s.turn())) / last);
            let start = out.survival.len();
            out.survival.resize(start + tiles, 0.0);
            out.survival_mask.resize(start + tiles, 0.0);
            for &(tile, alive) in &stored.survivors {
                let token = start + usize::from(tile.map(v, board).index());
                out.survival[token] = f32::from(u8::from(alive));
                out.survival_mask[token] = 1.0;
            }
            out.reply.push(stored.reply.map_or(-1, |action| i32::from(slot(board, action, v))));
            out.rows += 1;
        }
        out
    }
}

/// Appends `side`'s strikers at `s`, in the view `v`, and each one's chance of its first target, from the
/// weights of its side's options, to the batch's row `row`. A side whose weights do not fit its strikers
/// adds none.
fn add_picks(
    rules: &Ruleset,
    s: &State,
    side: Side,
    v: Sym,
    weights: &[f64],
    row: u32,
    out: &mut TrainingBatch,
) {
    let mut strikers = Vec::new();
    triples(rules, s, side, v, &mut strikers);
    if let Some(chances) = marginals(weights, strikers.len()) {
        out.pick_rows.extend(core::iter::repeat_n(row, strikers.len()));
        out.picks.extend(strikers);
        out.pick_targets.extend(chances);
    }
}

#[cfg(test)]
mod tests {
    use phalanx_core::{Params, Ruleset};

    use super::{SampleStore, Window};

    #[test]
    fn a_new_store_is_empty_under_its_rules() {
        let rules = Ruleset::new(Params {
            radius: 2,
            pieces_per_side: 3,
            start_row: 2,
            points_to_win: 1,
            ..Params::default()
        })
        .expect("a valid ruleset");
        let store = SampleStore::new(rules.clone(), Window::baseline(), 1);
        assert!(store.is_empty());
        assert_eq!((store.len(), store.total(), store.games()), (0, 0, 0));
        assert_eq!(store.rules(), &rules);
    }
}
