//! A pretend network for the tests: logits as plain functions of what each request holds, and a driver
//! that serves a batcher with it until the batcher is done.
#![allow(dead_code, reason = "each test file uses some of these")]

use std::time::Duration;

use phalanx_learn::encode::{GLOBALS, Triple, global};
use phalanx_learn::net::{Batch, Batcher, Taken};

/// A pretend network: logits as plain functions of what a request holds.
pub struct Fake {
    /// The value logits from a request's tiles and whole-board numbers.
    pub value: fn(&[f32], &[f32]) -> [f32; 3],
    /// A move's logit from its slot.
    pub moves: fn(u16) -> f32,
    /// A pick's two logits from its triple.
    pub picks: fn(Triple) -> [f32; 2],
}

/// Logits of 0 everywhere: even chances.
pub const EVEN: Fake = Fake { value: |_, _| [0.0; 3], moves: |_| 0.0, picks: |_| [0.0; 2] };

/// A network whose logits vary with everything a request holds, so that a misrouted answer shows.
pub const VARIED: Fake = Fake {
    value: |tiles, globals| {
        let sum: f32 = tiles.iter().sum();
        [sum / 100.0, globals[global::TURN], -sum / 150.0]
    },
    moves: |slot| f32::from(slot % 97) / 13.0,
    picks: |t| [f32::from(t[1]) / 20.0, f32::from(t[2]) / 30.0],
};

/// Stops its batcher if dropped while the test is failing: callers still waiting are woken, so a failed
/// assertion shows as a failure and not as a hang.
pub struct StopOnFailure(pub Batcher);

impl Drop for StopOnFailure {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.stop();
        }
    }
}

/// The answers `fake` gives the batch, as the driver hands them over.
pub fn outputs(batch: &Batch, fake: &Fake) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let rows = batch.len();
    let per = batch.tiles.len() / rows.max(1);
    let values = (0..rows)
        .flat_map(|r| {
            (fake.value)(&batch.tiles[r * per..][..per], &batch.globals[r * GLOBALS..][..GLOBALS])
        })
        .collect();
    let moves = batch.slots.iter().map(|&s| (fake.moves)(s)).collect();
    let picks = batch.picks.iter().flat_map(|&t| (fake.picks)(t)).collect();
    (values, moves, picks)
}

/// Answers one batch with `fake`.
pub fn answer(batch: Box<Batch>, fake: &Fake) {
    let (values, moves, picks) = outputs(&batch, fake);
    (*batch).answer(&values, &moves, &picks).expect("answers that fit");
}

/// Serves `batcher` with `fake` until it is done, taking up to `most` requests a batch: each batch's size.
pub fn serve(batcher: &Batcher, most: usize, fake: &Fake) -> Vec<usize> {
    let mut sizes = Vec::new();
    loop {
        match batcher.take(most, Duration::from_millis(2)) {
            Taken::Batch(batch) => {
                sizes.push(batch.len());
                answer(batch, fake);
            }
            Taken::Idle => {}
            Taken::Done => return sizes,
        }
    }
}
