//! The engine as a Python module, `phalanx_train._engine` (design-achilles-v0.1 N9, 5): what Achilles'
//! trainer asks of the Rust engine. This crate only converts between Python and `phalanx-learn`, where
//! the work and its tests are.
//!
//! - `layout`, `move_geometry` and `displacements`: the sizes and tables the network is built from.
//! - `encode_position`: one position as the network sees it.
//! - `SelfPlay`: many self-play games at once, on Rust threads; `take` hands Python the positions their
//!   searches are waiting on, as one batch, and `answer` hands the network's logits back.
//! - `Store`: the window of recent positions, and training batches drawn from it.
//! - `Ladder`: Achilles against Diogenes at each rung, served the same way.
//! - `games_header` and `summaries`: the games files' header, and what each game came to.
//! - `random_openings` and `diogenes_values`: what an opening book is made from (design-gumbel 9).
#![allow(
    clippy::needless_pass_by_value,
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "PyO3 passes arguments by value, and the constructors take every knob as a keyword"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use numpy::prelude::*;
use numpy::{PyArray1, PyArray2, PyReadonlyArrayDyn};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use phalanx_ai::Achilles;
use phalanx_core::{Action, Ruleset, Side, State, Sym};
use phalanx_learn::book;
use phalanx_learn::encode::{self, Encoded, GLOBALS, Layout, PER_TILE, TILE_FEATURES};
use phalanx_learn::ladder::{Ladder as Climb, LadderConfig};
use phalanx_learn::net::{Batch, Batcher, Taken};
use phalanx_learn::record::{self, Decision, RecordError};
use phalanx_learn::selfplay::{Book, Games, Opening, Resign, SelfPlayConfig};
use phalanx_learn::store::{SampleStore, TrainingBatch, Window};
use phalanx_search::{Alpha, FirstPlay, Gumbel, InteriorRule, RootNoise, RootRule, Settings};

/// The ruleset with the id `id`, such as `phalanx-v4`.
fn rules_of(id: &str) -> PyResult<Ruleset> {
    id.parse::<Ruleset>()
        .map_err(|e| PyValueError::new_err(format!("{id:?} is not a ruleset id: {e:?}")))
}

/// A position as Python writes it.
fn position_of(rules: &Ruleset, ppn: &str) -> PyResult<State> {
    rules.parse(ppn).map_err(|e| PyValueError::new_err(format!("{ppn:?} is not a position: {e:?}")))
}

/// A decision as Python writes it (design-gumbel 9): `[0, index]` for the action of that index on the
/// board, and `[1, athens, sparta]` for both sides' options at a joint pick.
fn decision_of(rules: &Ruleset, written: &[u32]) -> PyResult<Decision> {
    match *written {
        [0, index] => u16::try_from(index)
            .ok()
            .and_then(|index| Action::from_index(rules.board(), index))
            .map(Decision::Action)
            .ok_or_else(|| PyValueError::new_err(format!("no action has the index {index}"))),
        [1, athens, sparta] => Ok(Decision::Picks([athens, sparta])),
        _ => Err(PyValueError::new_err("a decision is [0, action] or [1, athens, sparta]")),
    }
}

/// A decision written as Python reads it: the form `decision_of` takes.
fn written(decision: &Decision) -> Vec<u32> {
    match *decision {
        Decision::Action(action) => vec![0, u32::from(action.index())],
        Decision::Picks([athens, sparta]) => vec![1, athens, sparta],
    }
}

/// A book of openings as Python writes it: each opening its decisions.
fn openings_of(rules: &Ruleset, book: &[Vec<Vec<u32>>]) -> PyResult<Vec<Vec<Decision>>> {
    book.iter().map(|opening| opening.iter().map(|d| decision_of(rules, d)).collect()).collect()
}

/// A count as a seed's offset.
fn offset(i: usize) -> u64 {
    u64::try_from(i).unwrap_or(u64::MAX)
}

/// Integers as a NumPy array of int64.
fn ints<T: Into<i64>>(py: Python<'_>, values: impl Iterator<Item = T>) -> Bound<'_, PyArray1<i64>> {
    PyArray1::from_vec(py, values.map(Into::into).collect())
}

/// A position's tiles' features and whole-board numbers.
type Encoding<'py> = (Bound<'py, PyArray2<f32>>, Bound<'py, PyArray1<f32>>);

/// The finished games' records, one after another, and the games that failed with why.
type Finished<'py> = (Bound<'py, PyBytes>, Vec<(usize, String)>);

/// The sizes of the network's inputs and outputs under `rules` (design-achilles-v0.1 1): tiles, slots,
/// displacement ids, features, whole-board numbers, and the rules' counts the side questions classify.
#[pyfunction]
#[pyo3(signature = (rules = "phalanx-v4"))]
fn layout<'py>(py: Python<'py>, rules: &str) -> PyResult<Bound<'py, PyDict>> {
    let rules = rules_of(rules)?;
    let layout = Layout::of(rules.board());
    let params = rules.params();
    let out = PyDict::new(py);
    out.set_item("tiles", layout.tiles)?;
    out.set_item("slots", layout.slots)?;
    out.set_item("displacements", layout.displacements)?;
    out.set_item("tile_features", TILE_FEATURES)?;
    out.set_item("globals", GLOBALS)?;
    out.set_item("per_tile", PER_TILE)?;
    out.set_item("tile_extras", (encode::tile::EXTRAS.start, encode::tile::EXTRAS.end))?;
    out.set_item("global_extras", (encode::global::EXTRAS.start, encode::global::EXTRAS.end))?;
    out.set_item("points_to_win", params.points_to_win)?;
    out.set_item("pieces_per_side", params.pieces_per_side)?;
    out.set_item("round_limit", params.round_limit)?;
    out.set_item("latest_win", encode::latest_win(&rules))?;
    Ok(out)
}

/// Each move slot's start token, end token and facing, one row a slot (design-achilles-v0.1 1.4): the
/// end is −1 for a move off the board.
#[pyfunction]
#[pyo3(signature = (rules = "phalanx-v4"))]
fn move_geometry<'py>(py: Python<'py>, rules: &str) -> PyResult<Bound<'py, PyArray2<i64>>> {
    let rules = rules_of(rules)?;
    let table = encode::geometry(rules.board());
    let flat = table.iter().flat_map(|&(start, end, facing)| {
        [i64::from(start), end.map_or(-1, i64::from), i64::from(facing)]
    });
    ints(py, flat).reshape([table.len(), 3])
}

/// The displacement id of every pair of tokens, the tiles and then the whole-board token
/// (design-achilles-v0.1 1.4).
#[pyfunction]
#[pyo3(signature = (rules = "phalanx-v4"))]
fn displacements<'py>(py: Python<'py>, rules: &str) -> PyResult<Bound<'py, PyArray2<i64>>> {
    let rules = rules_of(rules)?;
    let tokens = usize::from(rules.board().tile_count()) + 1;
    let (table, _) = encode::displacements(rules.board());
    ints(py, table.into_iter()).reshape([tokens, tokens])
}

/// The position `ppn` as the network sees it through the symmetry `sym` after its side's view: its tiles'
/// features, one row a tile, and its whole-board numbers.
#[pyfunction]
#[pyo3(signature = (ppn, rules = "phalanx-v4", sym = 0, extras = true))]
fn encode_position<'py>(
    py: Python<'py>,
    ppn: &str,
    rules: &str,
    sym: usize,
    extras: bool,
) -> PyResult<Encoding<'py>> {
    let rules = rules_of(rules)?;
    let s: State = rules
        .parse(ppn)
        .map_err(|e| PyValueError::new_err(format!("{ppn:?} is not a position: {e:?}")))?;
    let g = *Sym::ALL.get(sym).ok_or_else(|| PyValueError::new_err("a symmetry is 0 to 11"))?;
    let encoded = Encoded::new(&rules, &s, encode::view(&s, g), extras);
    let tiles = usize::from(rules.board().tile_count());
    let features = PyArray1::from_vec(py, encoded.tiles).reshape([tiles, TILE_FEATURES])?;
    Ok((features, PyArray1::from_slice(py, &encoded.globals)))
}

/// A games file's header for `rules`: the bytes a file starts with, before its games.
#[pyfunction]
#[pyo3(signature = (rules = "phalanx-v4"))]
fn games_header<'py>(py: Python<'py>, rules: &str) -> PyResult<Bound<'py, PyBytes>> {
    let rules = rules_of(rules)?;
    let mut out = Vec::new();
    record::write_header(&rules, &mut out);
    Ok(PyBytes::new(py, &out))
}

/// The search's rules from the Gumbel knobs (design-gumbel 4): the root rule, the interior rule, which
/// applies only with the Gumbel root, and the constants.
fn gumbel_rules(
    gumbel: bool,
    k: u32,
    c_visit: f64,
    c_scale: f64,
    interior: bool,
    noise: bool,
) -> (RootRule, InteriorRule, Gumbel) {
    (
        if gumbel { RootRule::Gumbel } else { RootRule::Puct },
        if gumbel && interior { InteriorRule::Gumbel } else { InteriorRule::Puct },
        Gumbel { candidates: k, c_visit, c_scale, noise },
    )
}

/// A side as Python sees it.
const fn side_name(side: Side) -> &'static str {
    match side {
        Side::Athens => "athens",
        Side::Sparta => "sparta",
    }
}

/// The decisions of a game's opening that its summary names: its first four.
const OPENING_PLIES: usize = 4;

/// What each game in `data`, games one after another, came to: its seed, winner, reason and length,
/// its decisions and lessons, where it would have been resigned, its first four decisions as the
/// notation writes them (design-gumbel 9), and each side's sharpness over its move lessons
/// (design-gumbel M10): `sharpness` maps `athens` and `sparta` to the lessons, and the summed target
/// entropy, visit entropy and top target probability.
#[pyfunction]
#[pyo3(signature = (data, rules = "phalanx-v4"))]
fn summaries<'py>(py: Python<'py>, data: &[u8], rules: &str) -> PyResult<Vec<Bound<'py, PyDict>>> {
    let rules = rules_of(rules)?;
    let (games, error) = record::read_games(&rules, data);
    if let Some(e) = error {
        return Err(PyValueError::new_err(e.to_string()));
    }
    games
        .iter()
        .map(|game| {
            let out = PyDict::new(py);
            out.set_item("seed", game.seed)?;
            out.set_item("winner", game.outcome.winner.map(side_name))?;
            out.set_item("reason", game.outcome.reason.code())?;
            out.set_item("turns", game.turns)?;
            out.set_item("decisions", game.decisions.len())?;
            out.set_item("samples", game.samples.len())?;
            let first = &game.decisions[..game.decisions.len().min(OPENING_PLIES)];
            out.set_item("opening", book::notation(&rules, first).map_err(record_error)?)?;
            out.set_item(
                "would_resign",
                game.would_resign.map(|(ply, side)| (ply, side_name(side))),
            )?;
            let sharpness = game.sharpness(&rules).map_err(record_error)?;
            let by_side = PyDict::new(py);
            for (side, s) in Side::BOTH.into_iter().zip(sharpness) {
                let one = PyDict::new(py);
                one.set_item("lessons", s.lessons)?;
                one.set_item("target_entropy", s.target_entropy)?;
                one.set_item("visit_entropy", s.visit_entropy)?;
                one.set_item("top_target", s.top_target)?;
                by_side.set_item(side_name(side), one)?;
            }
            out.set_item("sharpness", by_side)?;
            Ok(out)
        })
        .collect()
}

/// A batcher that Python serves, and the batch it holds while the network judges it.
struct Pump {
    /// The batch handed out and not yet answered. Dropping it unanswered wakes its callers with no
    /// answer, so it must go before the threads behind the batcher are waited for.
    pending: Option<Box<Batch>>,
    tiles: usize,
}

impl Pump {
    /// The next batch from `batcher` (design-achilles-v0.1 3.2), waiting up to `wait_ms` with Python's
    /// lock released: `None` once no more will come, a dict with `rows` 0 if none came in time, and
    /// otherwise the batch's arrays.
    fn take<'py>(
        &mut self,
        py: Python<'py>,
        batcher: &Batcher,
        most: usize,
        wait_ms: f64,
    ) -> PyResult<Option<Bound<'py, PyDict>>> {
        if self.pending.is_some() {
            return Err(PyRuntimeError::new_err("answer the batch taken before taking another"));
        }
        if !wait_ms.is_finite() || wait_ms < 0.0 {
            return Err(PyValueError::new_err("wait_ms is a time of 0 or more"));
        }
        let wait = Duration::from_secs_f64(wait_ms / 1_000.0);
        let batcher = batcher.clone();
        match py.detach(move || batcher.take(most, wait)) {
            Taken::Done => Ok(None),
            Taken::Idle => {
                let out = PyDict::new(py);
                out.set_item("rows", 0)?;
                Ok(Some(out))
            }
            Taken::Batch(batch) => {
                let out = batch_dict(py, &batch, self.tiles)?;
                self.pending = Some(batch);
                Ok(Some(out))
            }
        }
    }

    /// Answers the batch taken: three value logits a row, a logit a slot, and two a pick, each array
    /// C-contiguous.
    fn answer(
        &mut self,
        values: &PyReadonlyArrayDyn<'_, f32>,
        moves: &PyReadonlyArrayDyn<'_, f32>,
        picks: &PyReadonlyArrayDyn<'_, f32>,
    ) -> PyResult<()> {
        let (values, moves, picks) = (values.as_slice()?, moves.as_slice()?, picks.as_slice()?);
        let batch = self
            .pending
            .take()
            .ok_or_else(|| PyRuntimeError::new_err("no batch is waiting for an answer"))?;
        (*batch).answer(values, moves, picks).map_err(|e| {
            PyValueError::new_err(format!(
                "the answer does not fit the batch ({e:?}); it was dropped"
            ))
        })
    }
}

/// A batch's arrays: its rows, tiles `[rows, tiles, features]`, globals `[rows, numbers]`, the slots
/// asked about and each one's row, and the picks asked about `[picks, 3]` and each one's row.
fn batch_dict<'py>(py: Python<'py>, batch: &Batch, tiles: usize) -> PyResult<Bound<'py, PyDict>> {
    let rows = batch.len();
    let out = PyDict::new(py);
    out.set_item("rows", rows)?;
    out.set_item(
        "tiles",
        PyArray1::from_slice(py, &batch.tiles).reshape([rows, tiles, TILE_FEATURES])?,
    )?;
    out.set_item("globals", PyArray1::from_slice(py, &batch.globals).reshape([rows, GLOBALS])?)?;
    out.set_item("slots", ints(py, batch.slots.iter().copied()))?;
    out.set_item("slot_rows", ints(py, batch.slot_rows.iter().copied()))?;
    let picks = ints(py, batch.picks.iter().flatten().copied()).reshape([batch.picks.len(), 3])?;
    out.set_item("picks", picks)?;
    out.set_item("pick_rows", ints(py, batch.pick_rows.iter().copied()))?;
    Ok(out)
}

fn ended() -> PyErr {
    PyRuntimeError::new_err("this has finished")
}

/// Many self-play games at once (design-achilles-v0.1 3.3, 5.3), each on its own thread, asking one
/// network through one batcher. Serve it with `take` and `answer` until `take` gives `None`, then
/// `finish`.
#[pyclass(module = "phalanx_train._engine")]
struct SelfPlay {
    pump: Pump,
    games: Option<Games>,
}

#[pymethods]
impl SelfPlay {
    /// Starts `games` games, `threads` at once, game i seeded from `seed + i`, with every self-play knob
    /// (design-achilles-v0.1 4.1). `noise_weight = None` turns root noise off, and `resign_threshold =
    /// None` resignation. ``first_play`` is `"fixed"`, an untried option worth `first_play_value`, or
    /// `"reduced"`, the position's value less `first_play_value` times the root of the priors tried.
    /// `gumbel` puts the Gumbel root rule on (design-gumbel 4), with `gumbel_k` candidates, σ's
    /// `gumbel_c_visit` and `gumbel_c_scale`, the interior rule if `gumbel_interior`, and its own noise
    /// if `gumbel_noise`.
    #[new]
    #[pyo3(signature = (
        *,
        games,
        threads,
        seed,
        rules = "phalanx-v4",
        extras = true,
        full = 800,
        quick = 100,
        full_share = 0.25,
        noise_weight = Some(0.25),
        noise_alpha = 10.83,
        noise_per_option = true,
        noise_on_quick = false,
        noise_on_picks = false,
        picks_full = true,
        sample_turns = 16,
        purify = 0.05,
        resign_threshold = None,
        resign_played_out = 0.1,
        c_init = 1.25,
        c_base = 19_652.0,
        even_share = 0.1,
        table_limit = 64,
        first_play = "fixed",
        first_play_value = 0.0,
        gumbel = false,
        gumbel_k = 16,
        gumbel_c_visit = 50.0,
        gumbel_c_scale = 1.0,
        gumbel_interior = true,
        gumbel_noise = true,
        opening_turns = 0,
        opening_temperature = 1.5,
        opening_share = 0.5,
        book = Vec::new(),
        book_share = 0.5,
    ))]
    fn new(
        games: usize,
        threads: usize,
        seed: u64,
        rules: &str,
        extras: bool,
        full: u32,
        quick: u32,
        full_share: f64,
        noise_weight: Option<f64>,
        noise_alpha: f64,
        noise_per_option: bool,
        noise_on_quick: bool,
        noise_on_picks: bool,
        picks_full: bool,
        sample_turns: u16,
        purify: f64,
        resign_threshold: Option<f64>,
        resign_played_out: f64,
        c_init: f64,
        c_base: f64,
        even_share: f64,
        table_limit: u32,
        first_play: &str,
        first_play_value: f64,
        gumbel: bool,
        gumbel_k: u32,
        gumbel_c_visit: f64,
        gumbel_c_scale: f64,
        gumbel_interior: bool,
        gumbel_noise: bool,
        opening_turns: u16,
        opening_temperature: f64,
        opening_share: f64,
        book: Vec<Vec<Vec<u32>>>,
        book_share: f64,
    ) -> PyResult<SelfPlay> {
        let rules = rules_of(rules)?;
        let tiles = usize::from(rules.board().tile_count());
        let opening = (opening_turns > 0).then_some(Opening {
            turns: opening_turns,
            temperature: opening_temperature,
            share: opening_share,
        });
        let book = if book.is_empty() {
            None
        } else {
            Some(Book { openings: openings_of(&rules, &book)?, share: book_share })
        };
        let first_play = match first_play {
            "fixed" => FirstPlay::Fixed(first_play_value),
            "reduced" => FirstPlay::Reduced(first_play_value),
            other => {
                return Err(PyValueError::new_err(format!(
                    "first_play is \"fixed\" or \"reduced\", not {other:?}"
                )));
            }
        };
        let alpha = if noise_per_option {
            Alpha::PerOption(noise_alpha)
        } else {
            Alpha::Fixed(noise_alpha)
        };
        let (root, interior, constants) = gumbel_rules(
            gumbel,
            gumbel_k,
            gumbel_c_visit,
            gumbel_c_scale,
            gumbel_interior,
            gumbel_noise,
        );
        let config = SelfPlayConfig {
            search: Settings {
                simulations: full,
                c_init,
                c_base,
                even_share,
                table_limit,
                first_play,
                root_noise: None,
                root,
                interior,
                gumbel: constants,
            },
            full,
            quick,
            full_share,
            noise: noise_weight.map(|weight| RootNoise { weight, alpha }),
            noise_on_quick,
            noise_on_picks,
            picks_full,
            sample_turns,
            purify,
            resign: resign_threshold
                .map(|threshold| Resign { threshold, played_out: resign_played_out }),
            opening,
            book,
            rules,
        };
        config.check().map_err(PyValueError::new_err)?;
        let games = Games::start(config, extras, games, threads, seed);
        Ok(SelfPlay { pump: Pump { pending: None, tiles }, games: Some(games) })
    }

    /// The next batch of positions the games wait on: `None` once every game has ended, a dict with
    /// `rows` 0 if none came within `wait_ms`, and otherwise the batch's arrays: `tiles`, `globals`,
    /// `slots` and `slot_rows`, `picks` and `pick_rows`.
    #[pyo3(signature = (most = 256, wait_ms = 2.0))]
    fn take<'py>(
        &mut self,
        py: Python<'py>,
        most: usize,
        wait_ms: f64,
    ) -> PyResult<Option<Bound<'py, PyDict>>> {
        let batcher = self.games.as_ref().ok_or_else(ended)?.batcher().clone();
        self.pump.take(py, &batcher, most, wait_ms)
    }

    /// Answers the batch taken: `values` three logits a row (win, draw, loss for the side to act), `moves`
    /// a logit a slot, and `picks` two a pick (its first target, then its second).
    fn answer(
        &mut self,
        values: PyReadonlyArrayDyn<'_, f32>,
        moves: PyReadonlyArrayDyn<'_, f32>,
        picks: PyReadonlyArrayDyn<'_, f32>,
    ) -> PyResult<()> {
        self.pump.answer(&values, &moves, &picks)
    }

    /// Stops the games: those in progress are abandoned, and no more start.
    fn stop(&self) {
        if let Some(games) = &self.games {
            games.stop();
        }
    }

    /// How many games have finished.
    #[getter]
    fn finished(&self) -> usize {
        self.games.as_ref().map_or(0, Games::finished)
    }

    /// Stops whatever is still playing and returns the finished games, one after another as a games file
    /// holds them after its header, in the order of their numbers, and the numbers of the games that
    /// failed with why.
    fn finish<'py>(&mut self, py: Python<'py>) -> PyResult<Finished<'py>> {
        self.pump.pending = None;
        let games = self.games.take().ok_or_else(ended)?;
        let (records, failures) = py.detach(move || {
            games.stop();
            games.finish()
        });
        let mut data = Vec::new();
        for game in &records {
            record::write_game(game, &mut data);
        }
        let failures = failures.into_iter().map(|(i, e)| (i, format!("{e:?}"))).collect();
        Ok((PyBytes::new(py, &data), failures))
    }
}

/// A training batch's arrays (design-achilles-v0.1 4.3).
fn training_dict<'py>(
    py: Python<'py>,
    b: &TrainingBatch,
    tiles: usize,
) -> PyResult<Bound<'py, PyDict>> {
    let rows = b.rows;
    let out = PyDict::new(py);
    let floats = |values: &[f32]| PyArray1::from_slice(py, values);
    out.set_item("rows", rows)?;
    out.set_item("tiles", floats(&b.tiles).reshape([rows, tiles, TILE_FEATURES])?)?;
    out.set_item("globals", floats(&b.globals).reshape([rows, GLOBALS])?)?;
    out.set_item("kind", ints(py, b.kind.iter().copied()))?;
    out.set_item("value", ints(py, b.value.iter().copied()))?;
    out.set_item("move_slots", ints(py, b.move_slots.iter().copied()))?;
    out.set_item("move_rows", ints(py, b.move_rows.iter().copied()))?;
    out.set_item("move_targets", floats(&b.move_targets))?;
    out.set_item(
        "picks",
        ints(py, b.picks.iter().flatten().copied()).reshape([b.picks.len(), 3])?,
    )?;
    out.set_item("pick_rows", ints(py, b.pick_rows.iter().copied()))?;
    out.set_item("pick_targets", floats(&b.pick_targets))?;
    out.set_item("by_rules", floats(&b.by_rules))?;
    out.set_item("points", ints(py, b.points.iter().copied()).reshape([rows, 2])?)?;
    out.set_item("pieces", ints(py, b.pieces.iter().copied()).reshape([rows, 2])?)?;
    out.set_item("turns_left", floats(&b.turns_left))?;
    out.set_item("survival", floats(&b.survival).reshape([rows, tiles])?)?;
    out.set_item("survival_mask", floats(&b.survival_mask).reshape([rows, tiles])?)?;
    out.set_item("reply", ints(py, b.reply.iter().copied()))?;
    Ok(out)
}

/// A record error as Python's.
fn record_error(e: RecordError) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// The window of recent self-play positions (design-achilles-v0.1 4.4), and training batches drawn from
/// it.
#[pyclass(module = "phalanx_train._engine")]
struct Store {
    store: SampleStore,
    tiles: usize,
}

#[pymethods]
impl Store {
    /// An empty store under `rules`, whose window grows as KataGo's does from `start` positions, at most
    /// `most`, drawing batches from `seed`.
    #[new]
    #[pyo3(signature = (*, seed, rules = "phalanx-v4", start = 50_000, alpha = 0.75, beta = 0.4, most = 2_000_000))]
    fn new(
        seed: u64,
        rules: &str,
        start: usize,
        alpha: f64,
        beta: f64,
        most: usize,
    ) -> PyResult<Store> {
        if !(alpha.is_finite() && alpha > 0.0 && beta.is_finite() && beta >= 0.0) {
            return Err(PyValueError::new_err(
                "the window's alpha is above 0 and its beta 0 or more",
            ));
        }
        let rules = rules_of(rules)?;
        let tiles = usize::from(rules.board().tile_count());
        let window = Window { start, alpha, beta, most };
        Ok(Store { store: SampleStore::new(rules, window, seed), tiles })
    }

    /// Adds games one after another, as `SelfPlay.finish` returns them: the positions added.
    fn add(&mut self, data: &[u8]) -> PyResult<usize> {
        let (games, error) = record::read_games(self.store.rules(), data);
        if let Some(e) = error {
            return Err(record_error(e));
        }
        let mut added = 0;
        for game in &games {
            added += self.store.add(game).map_err(record_error)?;
        }
        Ok(added)
    }

    /// Adds a games file's games: the positions added, and whether the file was cut inside a game, whose
    /// part is left out.
    fn load(&mut self, data: &[u8]) -> PyResult<(usize, bool)> {
        let (rules, start) = record::read_header(data).map_err(record_error)?;
        if &rules != self.store.rules() {
            return Err(PyValueError::new_err(format!(
                "the file's games are under {rules}, the store's under {}",
                self.store.rules()
            )));
        }
        let (games, error) = record::read_games(&rules, &data[start..]);
        let cut = match error {
            None => false,
            Some(RecordError::Truncated) => true,
            Some(e) => return Err(record_error(e)),
        };
        let mut added = 0;
        for game in &games {
            added += self.store.add(game).map_err(record_error)?;
        }
        Ok((added, cut))
    }

    /// A training batch of `n` positions drawn from the window, each in a random one of the twelve
    /// symmetries if `augment`.
    #[pyo3(signature = (n, augment = true, extras = true))]
    fn batch<'py>(
        &mut self,
        py: Python<'py>,
        n: usize,
        augment: bool,
        extras: bool,
    ) -> PyResult<Bound<'py, PyDict>> {
        training_dict(py, &self.store.batch(n, augment, extras), self.tiles)
    }

    /// The training batch of the window's positions `picked`, each with the number of its symmetry, 0 to
    /// 11.
    #[pyo3(signature = (picked, extras = true))]
    fn batch_of<'py>(
        &self,
        py: Python<'py>,
        picked: Vec<(usize, usize)>,
        extras: bool,
    ) -> PyResult<Bound<'py, PyDict>> {
        let picked = picked
            .into_iter()
            .map(|(index, sym)| {
                Sym::ALL
                    .get(sym)
                    .map(|&g| (index, g))
                    .ok_or_else(|| PyValueError::new_err("a symmetry is 0 to 11"))
            })
            .collect::<PyResult<Vec<_>>>()?;
        training_dict(py, &self.store.batch_of(&picked, extras), self.tiles)
    }

    fn __len__(&self) -> usize {
        self.store.len()
    }

    /// Every position ever added.
    #[getter]
    fn total(&self) -> usize {
        self.store.total()
    }

    /// Every game ever added.
    #[getter]
    fn games(&self) -> usize {
        self.store.games()
    }

    /// The batch generator's state, to save and restore.
    #[getter]
    fn rng_state(&self) -> u64 {
        self.store.rng_state()
    }

    #[setter]
    fn set_rng_state(&mut self, state: u64) {
        self.store.set_rng_state(state);
    }
}

/// Achilles against Diogenes at each rung (design-achilles-v0.1 5.4), on Rust threads, Achilles' network
/// served as `SelfPlay`'s is. Serve it until `take` gives `None`, then `finish`.
#[pyclass(module = "phalanx_train._engine")]
struct Ladder {
    pump: Pump,
    ladder: Option<Climb>,
}

#[pymethods]
impl Ladder {
    /// Starts the ladder: at each of `rungs`, Diogenes' simulations, `pairs` pairs from `seed`, `threads`
    /// games at once, Achilles searching `simulations` with `c_init`, and with the Gumbel rules if
    /// `gumbel` (design-gumbel M7), without their noise unless `gumbel_noise`. With a `book` of
    /// openings (design-gumbel 9), each rung plays `pairs` pairs from each opening.
    #[new]
    #[pyo3(signature = (
        *,
        rungs,
        pairs,
        seed,
        threads,
        rules = "phalanx-v4",
        simulations = 800,
        c_init = 1.25,
        extras = true,
        gumbel = false,
        gumbel_k = 16,
        gumbel_c_visit = 50.0,
        gumbel_c_scale = 1.0,
        gumbel_interior = true,
        gumbel_noise = false,
        book = Vec::new(),
    ))]
    fn new(
        rungs: Vec<u32>,
        pairs: u32,
        seed: u64,
        threads: usize,
        rules: &str,
        simulations: u32,
        c_init: f64,
        extras: bool,
        gumbel: bool,
        gumbel_k: u32,
        gumbel_c_visit: f64,
        gumbel_c_scale: f64,
        gumbel_interior: bool,
        gumbel_noise: bool,
        book: Vec<Vec<Vec<u32>>>,
    ) -> PyResult<Ladder> {
        let rules = rules_of(rules)?;
        let tiles = usize::from(rules.board().tile_count());
        let book = openings_of(&rules, &book)?;
        let (root, interior, constants) = gumbel_rules(
            gumbel,
            gumbel_k,
            gumbel_c_visit,
            gumbel_c_scale,
            gumbel_interior,
            gumbel_noise,
        );
        if (gumbel || interior == InteriorRule::Gumbel) && !constants.is_valid() {
            return Err(PyValueError::new_err(
                "the Gumbel constants are at least one candidate, a c_visit of 0 or more and a c_scale above 0",
            ));
        }
        let achilles = Settings {
            simulations,
            c_init,
            root,
            interior,
            gumbel: constants,
            ..Achilles::settings()
        };
        let config = LadderConfig { rules, achilles, extras, rungs, pairs, seed, threads, book };
        Ok(Ladder { pump: Pump { pending: None, tiles }, ladder: Some(Climb::start(config)) })
    }

    /// The next batch, as `SelfPlay.take` gives it.
    #[pyo3(signature = (most = 64, wait_ms = 2.0))]
    fn take<'py>(
        &mut self,
        py: Python<'py>,
        most: usize,
        wait_ms: f64,
    ) -> PyResult<Option<Bound<'py, PyDict>>> {
        let batcher = self.ladder.as_ref().ok_or_else(ended)?.batcher().clone();
        self.pump.take(py, &batcher, most, wait_ms)
    }

    /// Answers the batch taken, as `SelfPlay.answer` does.
    fn answer(
        &mut self,
        values: PyReadonlyArrayDyn<'_, f32>,
        moves: PyReadonlyArrayDyn<'_, f32>,
        picks: PyReadonlyArrayDyn<'_, f32>,
    ) -> PyResult<()> {
        self.pump.answer(&values, &moves, &picks)
    }

    /// Stops the ladder: its games fail, and `finish` says so.
    fn stop(&self) {
        if let Some(ladder) = &self.ladder {
            ladder.stop();
        }
    }

    /// Each rung's match once the ladder is done: Diogenes' simulations, Achilles' wins, draws and
    /// losses, the same by side, the endings, the draws at the round limit, the mean length, the score
    /// and its 95% half-width, and each game as Achilles' side, the winner, the reason and its length.
    fn finish<'py>(&mut self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyDict>>> {
        self.pump.pending = None;
        let ladder = self.ladder.take().ok_or_else(ended)?;
        let rungs = py
            .detach(move || ladder.finish())
            .map_err(|e| PyRuntimeError::new_err(format!("the ladder stopped: {e:?}")))?;
        rungs
            .iter()
            .map(|rung| {
                let tally = rung.report.tally();
                let out = PyDict::new(py);
                out.set_item("simulations", rung.simulations)?;
                out.set_item("results", tally.results.to_vec())?;
                out.set_item(
                    "by_side",
                    tally.by_side.iter().map(|r| r.to_vec()).collect::<Vec<_>>(),
                )?;
                out.set_item("endings", tally.endings.to_vec())?;
                out.set_item("drawn", tally.drawn)?;
                out.set_item("mean_length", tally.mean_length)?;
                out.set_item("score", tally.score)?;
                out.set_item("interval", tally.interval)?;
                let games: Vec<_> = rung
                    .report
                    .games
                    .iter()
                    .map(|g| {
                        (
                            side_name(g.x_side),
                            g.outcome.winner.map(side_name),
                            g.outcome.reason.code(),
                            g.turns,
                        )
                    })
                    .collect();
                out.set_item("games", games)?;
                Ok(out)
            })
            .collect()
    }
}

/// `count` random openings of `plies` decisions each from the ruleset's start (design-gumbel 9),
/// opening i drawn with the seed `seed + i`, shorter where the game ends first: each as its decisions
/// as Python writes them, its notation, the position it reaches, and whether that position awaits a
/// move, as a game started from it must.
#[pyfunction]
#[pyo3(signature = (rules = "phalanx-v4", seed = 1, plies = 6, count = 100))]
fn random_openings<'py>(
    py: Python<'py>,
    rules: &str,
    seed: u64,
    plies: u32,
    count: usize,
) -> PyResult<Vec<Bound<'py, PyDict>>> {
    let rules = rules_of(rules)?;
    (0..count)
        .map(|i| {
            let (decisions, reached) =
                book::random_opening(&rules, seed.wrapping_add(offset(i)), plies);
            let out = PyDict::new(py);
            out.set_item("decisions", decisions.iter().map(written).collect::<Vec<_>>())?;
            out.set_item("notation", book::notation(&rules, &decisions).map_err(record_error)?)?;
            out.set_item("position", rules.show(&reached).to_string())?;
            out.set_item("awaits_move", book::awaits_move(&reached))?;
            Ok(out)
        })
        .collect()
}

/// Diogenes v0.1's value to Athens of each of `positions` (design-gumbel 9): his search at
/// `simulations` under his defaults, `threads` positions at once with Python's lock released, position
/// i drawing with the seed `seed + i`.
#[pyfunction]
#[pyo3(signature = (positions, rules = "phalanx-v4", simulations = 30_000, threads = 4, seed = 1))]
fn diogenes_values(
    py: Python<'_>,
    positions: Vec<String>,
    rules: &str,
    simulations: u32,
    threads: usize,
    seed: u64,
) -> PyResult<Vec<f32>> {
    let rules = rules_of(rules)?;
    let states =
        positions.iter().map(|ppn| position_of(&rules, ppn)).collect::<PyResult<Vec<State>>>()?;
    let values: Vec<Option<f32>> = py.detach(|| {
        let next = AtomicUsize::new(0);
        let mut values = vec![None; states.len()];
        thread::scope(|scope| {
            let workers: Vec<_> = (0..threads.clamp(1, states.len().max(1)))
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(s) = states.get(i) else { break };
                            let value = book::diogenes_value(
                                &rules,
                                s,
                                simulations,
                                seed.wrapping_add(offset(i)),
                            );
                            mine.push((i, value));
                        }
                        mine
                    })
                })
                .collect();
            for worker in workers {
                for (i, value) in worker.join().unwrap_or_default() {
                    values[i] = value;
                }
            }
        });
        values
    });
    values
        .into_iter()
        .enumerate()
        .map(|(i, value)| {
            value.ok_or_else(|| {
                PyRuntimeError::new_err(format!("Diogenes' search of position {i} stopped"))
            })
        })
        .collect()
}

/// The Phalanx engine for Achilles' trainer (design-achilles-v0.1).
#[pymodule]
mod _engine {
    #[pymodule_export]
    use super::Ladder;
    #[pymodule_export]
    use super::SelfPlay;
    #[pymodule_export]
    use super::Store;
    #[pymodule_export]
    use super::diogenes_values;
    #[pymodule_export]
    use super::displacements;
    #[pymodule_export]
    use super::encode_position;
    #[pymodule_export]
    use super::games_header;
    #[pymodule_export]
    use super::layout;
    #[pymodule_export]
    use super::move_geometry;
    #[pymodule_export]
    use super::random_openings;
    #[pymodule_export]
    use super::summaries;
}
