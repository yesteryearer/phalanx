//! Scratch: Achilles, his network served from Python, against Diogenes at one budget, through the arena
//! with every game's record kept. It is the ladder's match at a single rung (phalanx-learn's ladder.rs),
//! with records on, and its batches handed to Python as phalanx-py's `Ladder` hands them.
use std::thread::{self, JoinHandle};
use std::time::Duration;

use numpy::prelude::*;
use numpy::{PyArray1, PyReadonlyArrayDyn};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use phalanx_ai::{Achilles, Arena, Diogenes, Player, Report};
use phalanx_core::{Ruleset, Side};
use phalanx_learn::encode::{GLOBALS, TILE_FEATURES};
use phalanx_learn::net::{Batch, Batcher, NetEvaluator, Taken};
use phalanx_search::Settings;

fn ints<T: Into<i64>>(py: Python<'_>, values: impl Iterator<Item = T>) -> Bound<'_, PyArray1<i64>> {
    PyArray1::from_vec(py, values.map(Into::into).collect())
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Athens => "athens",
        Side::Sparta => "sparta",
    }
}

/// A batch's arrays, as phalanx-py's `batch_dict` lays them out.
fn batch_dict<'py>(py: Python<'py>, batch: &Batch, tiles: usize) -> PyResult<Bound<'py, PyDict>> {
    let rows = batch.len();
    let out = PyDict::new(py);
    out.set_item("rows", rows)?;
    out.set_item("tiles", PyArray1::from_slice(py, &batch.tiles).reshape([rows, tiles, TILE_FEATURES])?)?;
    out.set_item("globals", PyArray1::from_slice(py, &batch.globals).reshape([rows, GLOBALS])?)?;
    out.set_item("slots", ints(py, batch.slots.iter().copied()))?;
    out.set_item("slot_rows", ints(py, batch.slot_rows.iter().copied()))?;
    let picks = ints(py, batch.picks.iter().flatten().copied()).reshape([batch.picks.len(), 3])?;
    out.set_item("picks", picks)?;
    out.set_item("pick_rows", ints(py, batch.pick_rows.iter().copied()))?;
    Ok(out)
}

/// The match, on its own thread, while Python serves Achilles' network.
#[pyclass]
struct Match {
    batcher: Batcher,
    tiles: usize,
    pending: Option<Box<Batch>>,
    worker: Option<JoinHandle<Result<Report, String>>>,
}

#[pymethods]
impl Match {
    /// Starts `pairs` pairs from `seed`, `threads` games at once: Achilles searching `simulations` with
    /// `c_init`, as the ladder sets him, against Diogenes at `diogenes` simulations and his defaults.
    #[new]
    #[pyo3(signature = (*, diogenes, pairs, seed, threads, simulations = 800, c_init = 1.25, extras = true, rules = "phalanx-v4"))]
    fn new(
        diogenes: u32,
        pairs: u32,
        seed: u64,
        threads: usize,
        simulations: u32,
        c_init: f64,
        extras: bool,
        rules: &str,
    ) -> PyResult<Match> {
        let rules: Ruleset =
            rules.parse().map_err(|e| PyValueError::new_err(format!("{rules:?}: {e:?}")))?;
        let tiles = usize::from(rules.board().tile_count());
        let achilles = Settings { simulations, c_init, ..Achilles::settings() };
        let batcher = Batcher::new();
        let asking = batcher.clone();
        let worker = thread::spawn(move || {
            let arena = Arena {
                rules: rules.clone(),
                start: None,
                pairs,
                seed,
                threads,
                records: true,
                names: ["achilles".into(), format!("diogenes:sims={diogenes}")],
            };
            let x = |seed| {
                let net = NetEvaluator::new(asking.join(), extras);
                Box::new(Achilles::guided_by(rules.clone(), seed, achilles, net)) as Box<dyn Player>
            };
            let y = |seed| {
                let settings = Settings { simulations: diogenes, ..Settings::default() };
                Box::new(Diogenes::new(rules.clone(), seed, settings)) as Box<dyn Player>
            };
            let report = arena.run(&x, &y).map_err(|e| format!("{e:?}"));
            asking.close();
            report
        });
        Ok(Match { batcher, tiles, pending: None, worker: Some(worker) })
    }

    /// The next batch: `None` once the match is over, `rows` 0 if none came within `wait_ms`.
    #[pyo3(signature = (most = 64, wait_ms = 2.0))]
    fn take<'py>(&mut self, py: Python<'py>, most: usize, wait_ms: f64) -> PyResult<Option<Bound<'py, PyDict>>> {
        if self.pending.is_some() {
            return Err(PyRuntimeError::new_err("answer the batch taken before taking another"));
        }
        let wait = Duration::from_secs_f64(wait_ms.max(0.0) / 1_000.0);
        let batcher = self.batcher.clone();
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

    /// Answers the batch taken: three value logits a row, a logit a slot, and two a pick.
    fn answer(
        &mut self,
        values: PyReadonlyArrayDyn<'_, f32>,
        moves: PyReadonlyArrayDyn<'_, f32>,
        picks: PyReadonlyArrayDyn<'_, f32>,
    ) -> PyResult<()> {
        let batch = self.pending.take().ok_or_else(|| PyRuntimeError::new_err("no batch is waiting"))?;
        (*batch)
            .answer(values.as_slice()?, moves.as_slice()?, picks.as_slice()?)
            .map_err(|e| PyValueError::new_err(format!("the answer does not fit the batch: {e:?}")))
    }

    /// Stops the match: its games fail.
    fn stop(&self) {
        self.batcher.stop();
    }

    /// Every game once the match is over, by number: Achilles' side, the winner, the reason, the turns and
    /// the record (spec 5.6).
    fn finish<'py>(&mut self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyDict>>> {
        self.pending = None;
        let worker = self.worker.take().ok_or_else(|| PyRuntimeError::new_err("finished already"))?;
        let report = py
            .detach(move || worker.join())
            .map_err(|_| PyRuntimeError::new_err("the match's thread panicked"))?
            .map_err(|e| PyRuntimeError::new_err(format!("the match stopped: {e}")))?;
        report
            .games
            .iter()
            .map(|g| {
                let out = PyDict::new(py);
                out.set_item("achilles", side_name(g.x_side))?;
                out.set_item("winner", g.outcome.winner.map(side_name))?;
                out.set_item("reason", g.outcome.reason.code())?;
                out.set_item("turns", g.turns)?;
                out.set_item("record", g.record.clone())?;
                Ok(out)
            })
            .collect()
    }
}

#[pymodule]
mod _match {
    #[pymodule_export]
    use super::Match;
}
