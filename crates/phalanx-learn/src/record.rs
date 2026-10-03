//! Self-play games as records (design-achilles-v0.1 M4, 3.3): each game's decisions from the start and
//! the lessons its full searches left, in a small binary format, and the replay that gives back every
//! position with its pieces followed from move to move.
//!
//! A file is a header, then games until the end:
//!
//! - **Header:** the bytes `PHXG`, the format's version as a `u16`, and the ruleset's id as a `u16` length
//!   and its UTF-8 bytes. Every number is little-endian. The version is 2; version 1, which lacks the two
//!   lessons the Gumbel rules leave (design-gumbel M5), still reads.
//! - **Game:** its body's length as a `u32`, then the body:
//!   - the game's seed, `u64`;
//!   - the winner, `u8`: 0 for a draw, 1 for Athens, 2 for Sparta; the reason, `u8`: 0 centre,
//!     1 annihilation, 2 round limit, 3 time, 4 resignation; and the turn it ended on, `u16`;
//!   - where a game played out would have been resigned: the side, `u8` as the winner is written, 0 for
//!     none, and if there was one the decision, `u32`;
//!   - the decisions: their count, `u32`, then each as a tag, `u8`, and its body: 0 for an action and
//!     its absolute index, `u16`; 1 for a joint pick and both sides' options, `u32` each;
//!   - the samples: their count, `u32`, then each as the decision it came before, `u32`, the root's
//!     value to Athens, `f32`, a tag, `u8`, and its lesson: 0 for a move, the count of actions, `u16`,
//!     then each action's index, `u16`, and visits, `u32`; 1 for a pick where one side chooses, that side,
//!     `u8` (0 Athens, 1 Sparta), the count of options, `u16`, and each option's visits, `u32`; 2 for a
//!     pick where both choose, each side's count of options, `u16`, followed by its average mix, `f64`
//!     each; 3 for a move under the Gumbel rules, the count of actions, `u16`, then each action's index,
//!     `u16`, visits, `u32`, and improved probability, `f32`; 4 for a one-sided pick under the Gumbel
//!     rules, the side, `u8`, the count of options, `u16`, each option's visits, `u32`, then each
//!     option's improved probability, `f32`.

use core::fmt;

use phalanx_ai::Phalanx;
use phalanx_core::{Action, Board, Outcome, Reason, Ruleset, Side, State, Tile};
use phalanx_search::Game;

/// The file's first four bytes.
pub const MAGIC: [u8; 4] = *b"PHXG";

/// The format's version, which new files are written in.
pub const VERSION: u16 = 2;

/// The versions this code reads: 1, before the Gumbel rules' lessons, and 2.
pub const READABLE: [u16; 2] = [1, 2];

/// One decision of a game, in order from the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The side to act took this action.
    Action(Action),
    /// Both sides' options at a joint pick (spec 6.7), Athens' first.
    Picks([u32; 2]),
}

/// What a full search taught at one decision (design-achilles-v0.1 4.3).
#[derive(Clone, Debug, PartialEq)]
pub enum Lesson {
    /// A move: each legal action, in the game's order, with the visits its child had.
    Move(Vec<(Action, u32)>),
    /// A pick where only `side` chooses: each of its options' visits.
    Pick {
        /// The side that picks.
        side: Side,
        /// Each option's visits, by option.
        visits: Vec<u32>,
    },
    /// A pick where both sides choose: each side's average mix, Athens' first.
    Blind([Vec<f64>; 2]),
    /// A move under the Gumbel rules (design-gumbel M5): each legal action, in the game's order, with the
    /// visits its child had and its probability under the improved policy, the lesson proper.
    Improved(Vec<(Action, u32, f32)>),
    /// A pick where only `side` chooses, under the Gumbel rules: each option's visits and its improved
    /// probability.
    PickImproved {
        /// The side that picks.
        side: Side,
        /// Each option's visits, by option.
        visits: Vec<u32>,
        /// Each option's probability under the improved policy, by option.
        target: Vec<f32>,
    },
}

impl Lesson {
    /// Whether the lesson is a move's: a position where a side moves, not a combat's picks.
    pub const fn is_move(&self) -> bool {
        matches!(self, Lesson::Move(_) | Lesson::Improved(_))
    }
}

/// A position a full search judged, and what it taught (design-achilles-v0.1 3.3).
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// The decision it came before: its position is the one reached after the decisions before it.
    pub ply: u32,
    /// The search's value of the position, to Athens.
    pub value: f32,
    /// What it taught.
    pub lesson: Lesson,
}

/// A self-play game (design-achilles-v0.1 3.3).
#[derive(Clone, Debug, PartialEq)]
pub struct GameRecord {
    /// The game's seed.
    pub seed: u64,
    /// Its decisions from the start.
    pub decisions: Vec<Decision>,
    /// Its full searches' lessons, in order.
    pub samples: Vec<Sample>,
    /// How it ended: by the rules, or by resignation.
    pub outcome: Outcome,
    /// The turn it ended on.
    pub turns: u16,
    /// In a game played out despite resignation (design-achilles-v0.1 4.1), the first decision at which
    /// a side would have resigned, and that side.
    pub would_resign: Option<(u32, Side)>,
}

/// Why bytes are not a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordError {
    /// The file does not start with [`MAGIC`].
    Magic,
    /// A version this code does not read.
    Version(u16),
    /// The ruleset id is not one.
    Rules,
    /// The bytes end inside a game or the header: a file whose last game was cut off, as when writing
    /// it was interrupted.
    Truncated,
    /// A field holds what no record writes.
    Malformed(&'static str),
    /// Replaying the game broke the rules at this decision.
    Illegal(u32),
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecordError::Magic => f.write_str("not a game file"),
            RecordError::Version(v) => {
                write!(f, "game file version {v}, but only 1 and {VERSION} are read")
            }
            RecordError::Rules => f.write_str("the file's ruleset id is not one"),
            RecordError::Truncated => f.write_str("the bytes end inside a game"),
            RecordError::Malformed(what) => write!(f, "a record's {what} is malformed"),
            RecordError::Illegal(ply) => write!(f, "decision {ply} breaks the rules"),
        }
    }
}

/// A side as the records write a winner: 0 for none.
const fn winner_code(side: Option<Side>) -> u8 {
    match side {
        None => 0,
        Some(Side::Athens) => 1,
        Some(Side::Sparta) => 2,
    }
}

fn winner_of(code: u8) -> Result<Option<Side>, RecordError> {
    match code {
        0 => Ok(None),
        1 => Ok(Some(Side::Athens)),
        2 => Ok(Some(Side::Sparta)),
        _ => Err(RecordError::Malformed("side")),
    }
}

const fn reason_code(reason: Reason) -> u8 {
    match reason {
        Reason::Centre => 0,
        Reason::Annihilation => 1,
        Reason::RoundLimit => 2,
        Reason::Time => 3,
        Reason::Resignation => 4,
    }
}

fn reason_of(code: u8) -> Result<Reason, RecordError> {
    Ok(match code {
        0 => Reason::Centre,
        1 => Reason::Annihilation,
        2 => Reason::RoundLimit,
        3 => Reason::Time,
        4 => Reason::Resignation,
        _ => return Err(RecordError::Malformed("reason")),
    })
}

/// Appends a file's header for `rules` to `out`.
pub fn write_header(rules: &Ruleset, out: &mut Vec<u8>) {
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    let id = rules.to_string();
    out.extend_from_slice(&u16::try_from(id.len()).unwrap_or(u16::MAX).to_le_bytes());
    out.extend_from_slice(id.as_bytes());
}

/// A count as a record writes it: every count a game holds is far below the field's limit.
fn put_count<const N: usize>(out: &mut Vec<u8>, n: usize, bytes: fn(usize) -> Option<[u8; N]>) {
    out.extend_from_slice(&bytes(n).unwrap_or([u8::MAX; N]));
}

fn u16_bytes(n: usize) -> Option<[u8; 2]> {
    u16::try_from(n).ok().map(u16::to_le_bytes)
}

fn u32_bytes(n: usize) -> Option<[u8; 4]> {
    u32::try_from(n).ok().map(u32::to_le_bytes)
}

/// Appends `record` to `out`, its length first.
pub fn write_game(record: &GameRecord, out: &mut Vec<u8>) {
    let mut body = Vec::new();
    body.extend_from_slice(&record.seed.to_le_bytes());
    body.push(winner_code(record.outcome.winner));
    body.push(reason_code(record.outcome.reason));
    body.extend_from_slice(&record.turns.to_le_bytes());
    match record.would_resign {
        None => body.push(0),
        Some((ply, side)) => {
            body.push(winner_code(Some(side)));
            body.extend_from_slice(&ply.to_le_bytes());
        }
    }
    put_count(&mut body, record.decisions.len(), u32_bytes);
    for decision in &record.decisions {
        match decision {
            Decision::Action(action) => {
                body.push(0);
                body.extend_from_slice(&action.index().to_le_bytes());
            }
            Decision::Picks([athens, sparta]) => {
                body.push(1);
                body.extend_from_slice(&athens.to_le_bytes());
                body.extend_from_slice(&sparta.to_le_bytes());
            }
        }
    }
    put_count(&mut body, record.samples.len(), u32_bytes);
    for sample in &record.samples {
        body.extend_from_slice(&sample.ply.to_le_bytes());
        body.extend_from_slice(&sample.value.to_le_bytes());
        match &sample.lesson {
            Lesson::Move(visits) => {
                body.push(0);
                put_count(&mut body, visits.len(), u16_bytes);
                for (action, n) in visits {
                    body.extend_from_slice(&action.index().to_le_bytes());
                    body.extend_from_slice(&n.to_le_bytes());
                }
            }
            Lesson::Pick { side, visits } => {
                body.push(1);
                body.push(u8::from(*side == Side::Sparta));
                put_count(&mut body, visits.len(), u16_bytes);
                for n in visits {
                    body.extend_from_slice(&n.to_le_bytes());
                }
            }
            Lesson::Blind(mixes) => {
                body.push(2);
                for mix in mixes {
                    put_count(&mut body, mix.len(), u16_bytes);
                    for w in mix {
                        body.extend_from_slice(&w.to_le_bytes());
                    }
                }
            }
            Lesson::Improved(options) => {
                body.push(3);
                put_count(&mut body, options.len(), u16_bytes);
                for (action, n, p) in options {
                    body.extend_from_slice(&action.index().to_le_bytes());
                    body.extend_from_slice(&n.to_le_bytes());
                    body.extend_from_slice(&p.to_le_bytes());
                }
            }
            Lesson::PickImproved { side, visits, target } => {
                body.push(4);
                body.push(u8::from(*side == Side::Sparta));
                put_count(&mut body, visits.len(), u16_bytes);
                for n in visits {
                    body.extend_from_slice(&n.to_le_bytes());
                }
                for p in target.iter().take(visits.len()) {
                    body.extend_from_slice(&p.to_le_bytes());
                }
            }
        }
    }
    put_count(out, body.len(), u32_bytes);
    out.extend_from_slice(&body);
}

/// Reads little-endian fields from the front of a byte slice.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], RecordError> {
        if self.bytes.len() < n {
            return Err(RecordError::Truncated);
        }
        let (front, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(front)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], RecordError> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, RecordError> {
        Ok(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16, RecordError> {
        self.array().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Result<u32, RecordError> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64, RecordError> {
        self.array().map(u64::from_le_bytes)
    }

    fn f32(&mut self) -> Result<f32, RecordError> {
        self.array().map(f32::from_le_bytes)
    }

    fn f64(&mut self) -> Result<f64, RecordError> {
        self.array().map(f64::from_le_bytes)
    }

    /// A count of items, each at least `least` bytes long: no more than the bytes left could hold.
    fn count(&self, n: usize, least: usize) -> Result<usize, RecordError> {
        if n.saturating_mul(least) > self.bytes.len() {
            return Err(RecordError::Truncated);
        }
        Ok(n)
    }

    /// A count written as a `u16`, of items each at least `least` bytes long.
    fn short_count(&mut self, least: usize) -> Result<usize, RecordError> {
        let n = usize::from(self.u16()?);
        self.count(n, least)
    }
}

/// Reads a file's header: its ruleset, and the bytes the header took.
///
/// # Errors
/// Bytes that do not start with [`MAGIC`], another version, a ruleset id that is not one, or bytes that
/// end inside the header.
pub fn read_header(bytes: &[u8]) -> Result<(Ruleset, usize), RecordError> {
    let mut r = Reader { bytes };
    if r.array::<4>()? != MAGIC {
        return Err(RecordError::Magic);
    }
    let version = r.u16()?;
    if !READABLE.contains(&version) {
        return Err(RecordError::Version(version));
    }
    let length = usize::from(r.u16()?);
    let id = core::str::from_utf8(r.take(length)?).map_err(|_| RecordError::Rules)?;
    let rules = id.parse().map_err(|_| RecordError::Rules)?;
    Ok((rules, bytes.len() - r.bytes.len()))
}

/// Reads the games in `bytes`, which hold games one after another as [`write_game`] writes them. Returns
/// every whole game, and the error that stopped the reading, if one did: [`RecordError::Truncated`]
/// when the bytes end inside a game, as after an interrupted write.
pub fn read_games(rules: &Ruleset, bytes: &[u8]) -> (Vec<GameRecord>, Option<RecordError>) {
    let board = rules.board();
    let mut games = Vec::new();
    let mut r = Reader { bytes };
    while !r.bytes.is_empty() {
        let body = r.u32().and_then(|n| r.take(usize::try_from(n).unwrap_or(usize::MAX)));
        match body.and_then(|body| read_game(board, body)) {
            Ok(game) => games.push(game),
            Err(e) => return (games, Some(e)),
        }
    }
    (games, None)
}

/// Reads a whole file: its ruleset and every game.
///
/// # Errors
/// A header that is not one, or any game that is not whole.
pub fn read_file(bytes: &[u8]) -> Result<(Ruleset, Vec<GameRecord>), RecordError> {
    let (rules, start) = read_header(bytes)?;
    let (games, error) = read_games(&rules, &bytes[start..]);
    match error {
        Some(e) => Err(e),
        None => Ok((rules, games)),
    }
}

/// One game's body.
fn read_game(board: &Board, body: &[u8]) -> Result<GameRecord, RecordError> {
    let mut r = Reader { bytes: body };
    let seed = r.u64()?;
    let winner = winner_of(r.u8()?)?;
    let reason = reason_of(r.u8()?)?;
    let turns = r.u16()?;
    let would_resign = match winner_of(r.u8()?)? {
        None => None,
        Some(side) => Some((r.u32()?, side)),
    };
    let n = usize::try_from(r.u32()?).unwrap_or(usize::MAX);
    let mut decisions = Vec::with_capacity(r.count(n, 3)?);
    for _ in 0..n {
        decisions.push(match r.u8()? {
            0 => {
                let index = r.u16()?;
                Decision::Action(
                    Action::from_index(board, index).ok_or(RecordError::Malformed("action"))?,
                )
            }
            1 => Decision::Picks([r.u32()?, r.u32()?]),
            _ => return Err(RecordError::Malformed("decision")),
        });
    }
    let n = usize::try_from(r.u32()?).unwrap_or(usize::MAX);
    let mut samples = Vec::with_capacity(r.count(n, 9)?);
    for _ in 0..n {
        let ply = r.u32()?;
        let value = r.f32()?;
        let lesson = match r.u8()? {
            0 => {
                let k = r.short_count(6)?;
                let mut visits = Vec::with_capacity(k);
                for _ in 0..k {
                    let index = r.u16()?;
                    let action =
                        Action::from_index(board, index).ok_or(RecordError::Malformed("action"))?;
                    visits.push((action, r.u32()?));
                }
                Lesson::Move(visits)
            }
            1 => {
                let side = match r.u8()? {
                    0 => Side::Athens,
                    1 => Side::Sparta,
                    _ => return Err(RecordError::Malformed("side")),
                };
                let k = r.short_count(4)?;
                let visits = (0..k).map(|_| r.u32()).collect::<Result<_, _>>()?;
                Lesson::Pick { side, visits }
            }
            2 => {
                let mut mix = || -> Result<Vec<f64>, RecordError> {
                    let k = r.short_count(8)?;
                    (0..k).map(|_| r.f64()).collect()
                };
                let athens = mix()?;
                let sparta = mix()?;
                Lesson::Blind([athens, sparta])
            }
            3 => {
                let k = r.short_count(10)?;
                let mut options = Vec::with_capacity(k);
                for _ in 0..k {
                    let index = r.u16()?;
                    let action =
                        Action::from_index(board, index).ok_or(RecordError::Malformed("action"))?;
                    let n = r.u32()?;
                    options.push((action, n, r.f32()?));
                }
                Lesson::Improved(options)
            }
            4 => {
                let side = match r.u8()? {
                    0 => Side::Athens,
                    1 => Side::Sparta,
                    _ => return Err(RecordError::Malformed("side")),
                };
                let k = r.short_count(8)?;
                let visits = (0..k).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
                let target = (0..k).map(|_| r.f32()).collect::<Result<Vec<_>, _>>()?;
                Lesson::PickImproved { side, visits, target }
            }
            _ => return Err(RecordError::Malformed("lesson")),
        };
        samples.push(Sample { ply, value, lesson });
    }
    if !r.bytes.is_empty() {
        return Err(RecordError::Malformed("length"));
    }
    Ok(GameRecord {
        seed,
        decisions,
        samples,
        outcome: Outcome { winner, reason },
        turns,
        would_resign,
    })
}

/// How sharp a game's move lessons were for one side (design-gumbel M10): how many there were, and the
/// sums of their targets' entropies, their visits' entropies and their targets' largest probabilities, so
/// that a mean comes out by dividing by `lessons`. A move lesson's target is the improved policy under
/// the Gumbel rules, and the visit shares otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sharpness {
    /// The side's move lessons.
    pub lessons: u32,
    /// The sum of the targets' entropies, in nats.
    pub target_entropy: f64,
    /// The sum of the visit distributions' entropies, in nats.
    pub visit_entropy: f64,
    /// The sum of the targets' largest probabilities.
    pub top_target: f64,
}

/// The entropy in nats of the distribution `weights` make once scaled to sum to 1: `−Σ p ln p` over the
/// positive weights; 0 with no weight.
pub fn entropy(weights: &[f64]) -> f64 {
    let total: f64 = weights.iter().filter(|&&w| w > 0.0).sum();
    if total <= 0.0 {
        return 0.0;
    }
    -weights
        .iter()
        .filter(|&&w| w > 0.0)
        .map(|&w| {
            let p = w / total;
            p * p.ln()
        })
        .sum::<f64>()
}

impl GameRecord {
    /// Each side's sharpness over the game's move lessons (design-gumbel M10), Athens' first: the side
    /// to act at each lesson's position, found by replaying the game under `rules`.
    ///
    /// # Errors
    /// A game that does not replay, or a sample past its end.
    pub fn sharpness(&self, rules: &Ruleset) -> Result<[Sharpness; 2], RecordError> {
        let replayed = self.replay(rules)?;
        let mut out = [Sharpness::default(); 2];
        for sample in &self.samples {
            let ply = usize::try_from(sample.ply).map_err(|_| RecordError::Malformed("ply"))?;
            let state = replayed.states.get(ply).ok_or(RecordError::Malformed("ply"))?;
            let (visits, target): (Vec<f64>, Vec<f64>) = match &sample.lesson {
                Lesson::Move(options) => {
                    let visits: Vec<f64> = options.iter().map(|&(_, n)| f64::from(n)).collect();
                    (visits.clone(), visits)
                }
                Lesson::Improved(options) => (
                    options.iter().map(|&(_, n, _)| f64::from(n)).collect(),
                    options.iter().map(|&(_, _, p)| f64::from(p)).collect(),
                ),
                Lesson::Pick { .. } | Lesson::PickImproved { .. } | Lesson::Blind(_) => continue,
            };
            let sharpness = &mut out[usize::from(state.to_act() == Side::Sparta)];
            sharpness.lessons += 1;
            sharpness.target_entropy += entropy(&target);
            sharpness.visit_entropy += entropy(&visits);
            let total: f64 = target.iter().filter(|&&p| p > 0.0).sum();
            if total > 0.0 {
                sharpness.top_target += target.iter().copied().fold(0.0, f64::max) / total;
            }
        }
        Ok(out)
    }
}

/// No identity: an empty tile.
const NOBODY: u8 = u8::MAX;

/// A game replayed from its record (design-achilles-v0.1 M6): every position, and each piece followed by
/// an identity from move to move, so that what becomes of each is known.
#[derive(Clone, Debug)]
pub struct Replayed {
    /// The position before each decision, then the last position: one more than the decisions.
    pub states: Vec<State>,
    /// For each position, the identity of the piece on each tile, by tile index; `u8::MAX` for none.
    ids: Vec<[u8; 256]>,
    /// Whether each identity's piece is on the board in the last position.
    pub alive: Vec<bool>,
}

impl Replayed {
    /// The identity of the piece on `tile` at position `ply`, if one stands there.
    pub fn id(&self, ply: usize, tile: Tile) -> Option<u8> {
        let id = *self.ids.get(ply)?.get(usize::from(tile.index()))?;
        (id != NOBODY).then_some(id)
    }

    /// Whether the piece on `tile` at position `ply` is still on the board at the end.
    pub fn survives(&self, ply: usize, tile: Tile) -> Option<bool> {
        self.id(ply, tile).and_then(|id| self.alive.get(usize::from(id)).copied())
    }
}

impl GameRecord {
    /// Replays the game under `rules` from the start: every position, and each piece followed from move
    /// to move by an identity, numbered from 0 in the start's tile order, Athens' pieces first.
    ///
    /// # Errors
    /// A decision the position it meets does not offer, with its number.
    pub fn replay(&self, rules: &Ruleset) -> Result<Replayed, RecordError> {
        let game = Phalanx::new(rules.clone());
        let board = rules.board();
        let mut s = rules.initial();
        let mut here = [NOBODY; 256];
        let mut next_id = 0u8;
        for side in Side::BOTH {
            for piece in s.pieces(side) {
                here[usize::from(piece.tile.index())] = next_id;
                next_id += 1;
            }
        }
        let mut states = Vec::with_capacity(self.decisions.len() + 1);
        let mut ids = Vec::with_capacity(self.decisions.len() + 1);
        for (ply, decision) in (0u32..).zip(&self.decisions) {
            states.push(s);
            ids.push(here);
            let next = match *decision {
                Decision::Action(action) => {
                    let next = game.play(&s, action);
                    if let (Some(to), Some(_)) = (action.to(board), next) {
                        let from = usize::from(action.piece().index());
                        let id = core::mem::replace(&mut here[from], NOBODY);
                        here[usize::from(to.index())] = id;
                    }
                    next
                }
                Decision::Picks(picks) => game.play_joint(&s, picks),
            };
            s = next.ok_or(RecordError::Illegal(ply))?;
            // Only the actor moves; a piece gone from its tile fell in the combat.
            for (index, id) in here.iter_mut().enumerate() {
                let tile = u8::try_from(index).ok().and_then(|i| board.tile_at(i));
                if *id != NOBODY && tile.and_then(|t| s.piece_at(t)).is_none() {
                    *id = NOBODY;
                }
            }
        }
        states.push(s);
        ids.push(here);
        let mut alive = vec![false; usize::from(next_id)];
        for &id in here.iter().filter(|&&id| id != NOBODY) {
            if let Some(slot) = alive.get_mut(usize::from(id)) {
                *slot = true;
            }
        }
        Ok(Replayed { states, ids, alive })
    }
}
