//! Batched evaluation (design-achilles-v0.1 M1, 3.1, 3.2): many searches, each on its own thread, share
//! one network. A search's evaluator encodes the position it needs judged, hands it to the batcher and
//! waits. The driver takes the waiting positions as one batch, has the network judge them all at once,
//! and hands each search its answer. The search itself does not change: its evaluator simply blocks.

use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use phalanx_ai::Phalanx;
use phalanx_core::{Ruleset, Side, State, Sym};
use phalanx_search::{Choices, Evaluator, Player};

use crate::encode::{Encoded, GLOBALS, Triple, latest_win, slot, triples, view};

/// A position the network is asked about (design-achilles-v0.1 3.1), encoded in the side to act's view.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The tiles' features, row by row in canonical order.
    pub tiles: Vec<f32>,
    /// The whole-board numbers.
    pub globals: [f32; GLOBALS],
    /// The slots whose moves are asked about, in the view, in the order of the game's list of actions;
    /// empty unless the side to act moves.
    pub slots: Vec<u16>,
    /// The strikers whose picks are asked about, as triples in the view; empty unless a side picks.
    pub picks: Vec<Triple>,
}

/// The network's answer to a request (design-achilles-v0.1 3.1).
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// The logits of winning, drawing and losing, for the side to act.
    pub value: [f32; 3],
    /// A logit for each slot asked about, in the request's order.
    pub moves: Vec<f32>,
    /// Two logits for each pick asked about: for its first target, then its second.
    pub picks: Vec<[f32; 2]>,
}

/// What [`Batcher::take`] found.
pub enum Taken {
    /// Requests to judge.
    Batch(Box<Batch>),
    /// None arrived in the time allowed: the searches are busy, or waiting on something else.
    Idle,
    /// No more will come: the batcher was closed or stopped.
    Done,
}

/// Why an answer to a batch was refused: its arrays did not fit the batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerError {
    /// Not three value logits per request.
    Values,
    /// Not one logit per slot asked about.
    Moves,
    /// Not two logits per pick asked about.
    Picks,
}

/// What the batcher's lock guards.
struct Queue {
    /// Requests waiting to be taken, each with the channel its answer goes back on.
    pending: Vec<(Request, SyncSender<Answer>)>,
    /// Requests taken in batches not yet answered or dropped.
    in_flight: usize,
    /// Callers that may still ask.
    live: usize,
    /// No caller will ask again.
    closed: bool,
    /// Everything stops: every waiting caller is woken without an answer.
    stopped: bool,
}

/// The state the batcher, its callers and its batches share.
struct Shared {
    queue: Mutex<Queue>,
    /// Signals the driver: a request arrived, or a caller left.
    arrived: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        // A caller that panicked leaves the queue as it was; the others carry on.
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Collects the searches' requests into batches for the network (design-achilles-v0.1 3.2). Cloning it
/// gives another handle to the same batcher.
#[derive(Clone)]
pub struct Batcher {
    shared: Arc<Shared>,
}

impl Default for Batcher {
    fn default() -> Batcher {
        Batcher::new()
    }
}

impl Batcher {
    /// A batcher with no callers yet.
    pub fn new() -> Batcher {
        let queue =
            Queue { pending: Vec::new(), in_flight: 0, live: 0, closed: false, stopped: false };
        Batcher { shared: Arc::new(Shared { queue: Mutex::new(queue), arrived: Condvar::new() }) }
    }

    /// A new caller. While it lives, a batch waits for its request, or for the time allowed, before it is
    /// taken with fewer than the most.
    pub fn join(&self) -> Caller {
        self.shared.lock().live += 1;
        Caller { shared: Arc::clone(&self.shared) }
    }

    /// Waits for requests and takes up to `most` of them, the oldest first: as soon as `most` are waiting,
    /// or every live caller is waiting on an answer, or `wait` has passed with some waiting. [`Taken::Idle`]
    /// if `wait` passes with none; [`Taken::Done`] once the batcher is stopped, or closed with none
    /// waiting.
    pub fn take(&self, most: usize, wait: Duration) -> Taken {
        let deadline = Instant::now() + wait;
        let mut queue = self.shared.lock();
        loop {
            if queue.stopped {
                return Taken::Done;
            }
            let pending = queue.pending.len();
            let everyone = pending + queue.in_flight >= queue.live;
            if pending > 0 && (pending >= most.max(1) || everyone || queue.closed) {
                return Taken::Batch(Box::new(self.batch(&mut queue, most.max(1))));
            }
            if pending == 0 && queue.closed {
                return Taken::Done;
            }
            let now = Instant::now();
            if now >= deadline {
                return if pending > 0 {
                    Taken::Batch(Box::new(self.batch(&mut queue, most.max(1))))
                } else {
                    Taken::Idle
                };
            }
            queue = self
                .shared
                .arrived
                .wait_timeout(queue, deadline - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Takes up to `most` of the waiting requests, the oldest first.
    fn batch(&self, queue: &mut Queue, most: usize) -> Batch {
        let n = most.min(queue.pending.len());
        queue.in_flight += n;
        Batch::new(queue.pending.drain(..n), Arc::clone(&self.shared))
    }

    /// Declares that no caller will ask again: [`take`](Batcher::take) gives [`Taken::Done`] once the
    /// waiting requests are taken.
    pub fn close(&self) {
        self.shared.lock().closed = true;
        self.shared.arrived.notify_all();
    }

    /// Stops everything: every waiting caller is woken without an answer, and every later request gets
    /// none (design-achilles-v0.1 3.2), so a pause never hangs.
    pub fn stop(&self) {
        let dropped = {
            let mut queue = self.shared.lock();
            queue.stopped = true;
            core::mem::take(&mut queue.pending)
        };
        // Dropping the senders, outside the lock, wakes their callers with no answer.
        drop(dropped);
        self.shared.arrived.notify_all();
    }

    /// Whether [`stop`](Batcher::stop) was called.
    pub fn stopped(&self) -> bool {
        self.shared.lock().stopped
    }

    /// The live callers, the requests waiting, and the requests in batches not yet answered.
    pub fn counts(&self) -> (usize, usize, usize) {
        let queue = self.shared.lock();
        (queue.live, queue.pending.len(), queue.in_flight)
    }
}

/// One search's link to the batcher. Dropping it tells the batcher that this caller will not ask again.
pub struct Caller {
    shared: Arc<Shared>,
}

impl Caller {
    /// Asks the network about `request` and waits for the answer: `None` if the batcher is stopped or
    /// closed, or the request's batch was dropped unanswered.
    pub fn ask(&self, request: Request) -> Option<Answer> {
        let (sender, receiver) = sync_channel(1);
        {
            let mut queue = self.shared.lock();
            if queue.stopped || queue.closed {
                return None;
            }
            queue.pending.push((request, sender));
        }
        self.shared.arrived.notify_all();
        receiver.recv().ok()
    }
}

impl Drop for Caller {
    fn drop(&mut self) {
        let mut queue = self.shared.lock();
        queue.live = queue.live.saturating_sub(1);
        drop(queue);
        self.shared.arrived.notify_all();
    }
}

/// Requests taken together (design-achilles-v0.1 3.2), laid out as the network reads them, and the
/// callers waiting on their answers. Dropping a batch unanswered wakes its callers with no answer.
pub struct Batch {
    /// The requests' tiles, request by request.
    pub tiles: Vec<f32>,
    /// The requests' whole-board numbers, request by request.
    pub globals: Vec<f32>,
    /// Every slot asked about, request by request.
    pub slots: Vec<u16>,
    /// The request each slot belongs to.
    pub slot_rows: Vec<u32>,
    /// Every pick asked about, request by request.
    pub picks: Vec<Triple>,
    /// The request each pick belongs to.
    pub pick_rows: Vec<u32>,
    /// Each request's slots and picks, to split the answers.
    counts: Vec<(usize, usize)>,
    senders: Vec<SyncSender<Answer>>,
    shared: Arc<Shared>,
}

impl Batch {
    fn new(
        requests: impl Iterator<Item = (Request, SyncSender<Answer>)>,
        shared: Arc<Shared>,
    ) -> Batch {
        let mut batch = Batch {
            tiles: Vec::new(),
            globals: Vec::new(),
            slots: Vec::new(),
            slot_rows: Vec::new(),
            picks: Vec::new(),
            pick_rows: Vec::new(),
            counts: Vec::new(),
            senders: Vec::new(),
            shared,
        };
        for (row, (request, sender)) in (0u32..).zip(requests) {
            batch.tiles.extend_from_slice(&request.tiles);
            batch.globals.extend_from_slice(&request.globals);
            batch.slot_rows.extend(core::iter::repeat_n(row, request.slots.len()));
            batch.pick_rows.extend(core::iter::repeat_n(row, request.picks.len()));
            batch.counts.push((request.slots.len(), request.picks.len()));
            batch.slots.extend_from_slice(&request.slots);
            batch.picks.extend_from_slice(&request.picks);
            batch.senders.push(sender);
        }
        batch
    }

    /// The number of requests.
    pub fn len(&self) -> usize {
        self.senders.len()
    }

    /// Whether the batch holds no request.
    pub fn is_empty(&self) -> bool {
        self.senders.is_empty()
    }

    /// Hands each caller its answer: the requests' value logits, three each; a logit for each slot; and
    /// two for each pick, all in the batch's order.
    ///
    /// # Errors
    /// An array that does not fit the batch. The batch is then dropped, and its callers get no answer.
    pub fn answer(
        mut self,
        values: &[f32],
        moves: &[f32],
        picks: &[f32],
    ) -> Result<(), AnswerError> {
        if values.len() != 3 * self.len() {
            return Err(AnswerError::Values);
        }
        if moves.len() != self.slots.len() {
            return Err(AnswerError::Moves);
        }
        if picks.len() != 2 * self.picks.len() {
            return Err(AnswerError::Picks);
        }
        self.release();
        let (mut moves, mut picks) = (moves, picks);
        let senders = core::mem::take(&mut self.senders);
        let (values, _) = values.as_chunks::<3>();
        for ((sender, &(slots, strikers)), &value) in
            senders.into_iter().zip(&self.counts).zip(values)
        {
            let (mine, rest) = moves.split_at(slots);
            moves = rest;
            let (theirs, rest) = picks.split_at(2 * strikers);
            picks = rest;
            let answer =
                Answer { value, moves: mine.to_vec(), picks: theirs.as_chunks::<2>().0.to_vec() };
            // A caller that stopped waiting has nobody to answer.
            let _ = sender.send(answer);
        }
        Ok(())
    }

    /// Counts the batch's requests as no longer in flight.
    fn release(&mut self) {
        if self.senders.is_empty() {
            return;
        }
        let mut queue = self.shared.lock();
        queue.in_flight = queue.in_flight.saturating_sub(self.senders.len());
        drop(queue);
        self.shared.arrived.notify_all();
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        // Unanswered: its requests are no longer in flight, and dropping the senders wakes their callers
        // with no answer.
        self.release();
    }
}

/// Writes the softmax of `logits` into `out`, in f64: each weight `exp(l − max)` over their total.
pub fn softmax(logits: &[f32], out: &mut Vec<f64>) {
    out.clear();
    let top = logits.iter().map(|&l| f64::from(l)).fold(f64::NEG_INFINITY, f64::max);
    out.extend(logits.iter().map(|&l| (f64::from(l) - top).exp()));
    let total: f64 = out.iter().sum();
    for w in out.iter_mut() {
        *w /= total;
    }
}

/// Athens' value of the position `s` from the network's value logits (design-achilles-v0.1 N3): the side
/// to act's chance of winning less its chance of losing, turned to Athens' view, and scaled by the latest
/// win's payoff, so that a judged position never outranks a real win.
pub fn judge(rules: &Ruleset, s: &State, logits: [f32; 3]) -> f32 {
    let mut chances = Vec::with_capacity(3);
    softmax(&logits, &mut chances);
    let own = latest_win(rules) * (chances[0] - chances[2]);
    narrow(match s.to_act() {
        Side::Athens => own,
        Side::Sparta => -own,
    })
}

/// A value between −1 and 1, as the f32 the search's values use.
#[expect(clippy::cast_possible_truncation, reason = "a value in [−1, 1] rounds to the nearest f32")]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// The side a search's player is: Athens moves first.
const fn side_of(player: Player) -> Side {
    match player {
        Player::First => Side::Athens,
        Player::Second => Side::Sparta,
    }
}

/// The search's evaluator over the network (design-achilles-v0.1 3.1): it asks the batcher about each
/// position, from the side to act's view, and waits for the answer.
///
/// Its value is [`judge`]'s. At a move, the priors are the softmax of the legal moves' logits, in the
/// list's order. At a pick where one side chooses, each of its strikers with two targets gets its chance
/// of each from the softmax of its two logits, and an option weighs the product of its strikers' chances
/// of the targets its bits name. When the batcher gives no answer the evaluator has failed: its value is 0
/// and its priors are not numbers, which stops the search, and it asks nothing more.
pub struct NetEvaluator {
    caller: Caller,
    extras: bool,
    failed: bool,
    /// Scratch space for chances.
    chances: Vec<f64>,
}

impl NetEvaluator {
    /// An evaluator asking through `caller`, with the input extras on or off.
    pub fn new(caller: Caller, extras: bool) -> NetEvaluator {
        NetEvaluator { caller, extras, failed: false, chances: Vec::new() }
    }

    /// Whether the batcher has given no answer: the search's result since is not the network's.
    pub const fn failed(&self) -> bool {
        self.failed
    }

    /// Asks about `s` in the side to act's view, with `slots` and `picks` already in that view.
    fn ask(
        &mut self,
        rules: &Ruleset,
        s: &State,
        slots: Vec<u16>,
        picks: Vec<Triple>,
    ) -> Option<Answer> {
        if self.failed {
            return None;
        }
        let Encoded { tiles, globals } =
            Encoded::new(rules, s, view(s, Sym::IDENTITY), self.extras);
        let answer = self.caller.ask(Request { tiles, globals, slots, picks });
        self.failed = answer.is_none();
        answer
    }
}

impl Evaluator<Phalanx> for NetEvaluator {
    fn value(&mut self, game: &Phalanx, s: &State) -> f32 {
        self.ask(game.rules(), s, Vec::new(), Vec::new())
            .map_or(0.0, |answer| judge(game.rules(), s, answer.value))
    }

    fn evaluate(
        &mut self,
        game: &Phalanx,
        s: &State,
        choices: Choices<'_, phalanx_core::Action>,
        priors: &mut Vec<f64>,
    ) -> f32 {
        let rules = game.rules();
        let v = view(s, Sym::IDENTITY);
        let count = choices.count();
        let judged = match choices {
            Choices::Actions(_, actions) => {
                let slots = actions.iter().map(|&a| slot(rules.board(), a, v)).collect();
                self.ask(rules, s, slots, Vec::new()).and_then(|answer| {
                    (answer.moves.len() == count).then(|| {
                        softmax(&answer.moves, priors);
                        answer.value
                    })
                })
            }
            Choices::Picks(player, n) => {
                let mut picks = Vec::new();
                triples(rules, s, side_of(player), v, &mut picks);
                let strikers = picks.len();
                let fits =
                    u32::try_from(strikers).ok().and_then(|k| 1u32.checked_shl(k)) == Some(n);
                self.ask(rules, s, Vec::new(), picks).and_then(|answer| {
                    (fits && answer.picks.len() == strikers).then(|| {
                        let chances = &mut self.chances;
                        chances.clear();
                        for pair in &answer.picks {
                            let mut two = Vec::with_capacity(2);
                            softmax(pair, &mut two);
                            chances.extend(two);
                        }
                        priors.clear();
                        priors.extend((0..n).map(|option| {
                            (0..strikers)
                                .map(|j| chances[2 * j + usize::from((option >> j) & 1 == 1)])
                                .product::<f64>()
                        }));
                        answer.value
                    })
                })
            }
        };
        if let Some(value) = judged {
            judge(rules, s, value)
        } else {
            // No answer, or one that does not fit: priors the search refuses.
            priors.clear();
            priors.resize(count, f64::NAN);
            0.0
        }
    }
}
