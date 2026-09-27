//! The arena (spec 6.7): any two players against each other, headless, in pairs of games from the same
//! seeds with the sides swapped. The results are the same however many threads play them.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use phalanx_core::{
    ActionError, Assignment, AssignmentError, Labels, Outcome, Phase, Reason, Record, Ruleset,
    Side, State,
};
use phalanx_search::SplitMix64;

use crate::player::Player;

/// Builds a player for one game from that game's seed. The arena's threads share it.
pub type Factory<'a> = &'a (dyn Fn(u64) -> Box<dyn Player> + Sync);

/// A match between two players, X and Y (spec 6.7).
#[derive(Clone, Debug)]
pub struct Arena {
    /// The rules.
    pub rules: Ruleset,
    /// The position every game starts from, which must await an action; `None` for the ruleset's start.
    pub start: Option<State>,
    /// The number of pairs. Pair p plays game 2p, with X as Athens, and game 2p + 1, with X as Sparta,
    /// from the same two seeds.
    pub pairs: u32,
    /// The match's seed. Pair p's seeds are the first two numbers of a generator seeded with `seed + p`:
    /// X's, then Y's.
    pub seed: u64,
    /// Worker threads, at least one. The results do not depend on how many.
    pub threads: usize,
    /// Whether to keep every game's record.
    pub records: bool,
    /// X's name and Y's, for the records.
    pub names: [String; 2],
}

impl Default for Arena {
    /// One pair from seed 1 under the default rules, on two threads (the development machine's limit),
    /// without records.
    fn default() -> Arena {
        Arena {
            rules: Ruleset::default(),
            start: None,
            pairs: 1,
            seed: 1,
            threads: 2,
            records: false,
            names: ["x".into(), "y".into()],
        }
    }
}

/// One game of a match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameResult {
    /// The side X played.
    pub x_side: Side,
    /// How the game ended.
    pub outcome: Outcome,
    /// The turn on which it ended.
    pub turns: u16,
    /// The game's record (spec 5.6), when the arena keeps them.
    pub record: Option<String>,
}

/// Why a match stopped: the lowest-numbered game that went wrong, the turn, and what happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArenaError {
    /// The game's number.
    pub game: usize,
    /// The turn.
    pub turn: u16,
    /// What went wrong.
    pub kind: ArenaErrorKind,
}

/// What stopped a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaErrorKind {
    /// The start position does not await an action.
    Start,
    /// A player owed an action and returned none.
    NoAction,
    /// A player's action was not legal.
    Action(ActionError),
    /// A side's picks did not fit the combat.
    Assignment(AssignmentError),
    /// The record refused a label or a turn.
    Record,
    /// A worker thread stopped before finishing its games, as when a player panics.
    Worker,
}

/// Every game of a match, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The games, by number.
    pub games: Vec<GameResult>,
}

impl Arena {
    /// Plays the match: `x` and `y` build X's and Y's player for each game from its seed.
    ///
    /// # Errors
    /// The lowest-numbered game that went wrong, whichever thread played it: a start that does not await
    /// an action, a player that owed an action and returned none, an illegal action, picks that do not
    /// fit, a label or turn the record refused, or a worker that stopped early.
    pub fn run(&self, x: Factory<'_>, y: Factory<'_>) -> Result<Report, ArenaError> {
        let total = usize::try_from(self.pairs).unwrap_or(usize::MAX).saturating_mul(2);
        let next = AtomicUsize::new(0);
        let mut slots: Vec<Option<Result<GameResult, ArenaError>>> = vec![None; total];
        thread::scope(|scope| {
            let workers: Vec<_> = (0..self.threads.clamp(1, total.max(1)))
                .map(|_| {
                    scope.spawn(|| {
                        let mut played = Vec::new();
                        loop {
                            let game = next.fetch_add(1, Ordering::Relaxed);
                            if game >= total {
                                return played;
                            }
                            played.push((game, self.play(game, x, y)));
                        }
                    })
                })
                .collect();
            for worker in workers {
                // A worker that panicked leaves its games' slots empty.
                if let Ok(played) = worker.join() {
                    for (game, result) in played {
                        if let Some(slot) = slots.get_mut(game) {
                            *slot = Some(result);
                        }
                    }
                }
            }
        });
        let mut games = Vec::with_capacity(total);
        for (game, slot) in slots.into_iter().enumerate() {
            match slot {
                Some(Ok(result)) => games.push(result),
                Some(Err(error)) => return Err(error),
                None => return Err(ArenaError { game, turn: 0, kind: ArenaErrorKind::Worker }),
            }
        }
        Ok(Report { games })
    }

    /// Plays game number `game`.
    fn play(&self, game: usize, x: Factory<'_>, y: Factory<'_>) -> Result<GameResult, ArenaError> {
        let rules = &self.rules;
        let mut pair =
            SplitMix64::new(self.seed.wrapping_add(u64::try_from(game / 2).unwrap_or(0)));
        let seeds = [pair.next_u64(), pair.next_u64()];
        let x_side = if game.is_multiple_of(2) { Side::Athens } else { Side::Sparta };
        let mut players = [x(seeds[0]), y(seeds[1])];
        // X's player for X's side, Y's for the other.
        let who = |side: Side| usize::from(side != x_side);
        let fail = |turn, kind| ArenaError { game, turn, kind };
        let mut s = self.start.unwrap_or_else(|| rules.initial());
        if s.phase() != Phase::Move {
            return Err(fail(s.turn(), ArenaErrorKind::Start));
        }
        let mut record = if self.records {
            let name = |side: Side| format!("{} seed {}", self.names[who(side)], seeds[who(side)]);
            let labels = Labels {
                date: String::new(),
                athens: name(Side::Athens),
                sparta: name(Side::Sparta),
                clock: "off".into(),
            };
            let record = Record::new(rules.clone(), labels, self.start)
                .map_err(|_| fail(s.turn(), ArenaErrorKind::Record))?;
            Some(record)
        } else {
            None
        };
        loop {
            if let Some(outcome) = s.outcome() {
                let record = record.map(|r| r.to_string());
                return Ok(GameResult { x_side, outcome, turns: s.turn(), record });
            }
            let turn = s.turn();
            let action = players[who(s.to_act())]
                .choose_action(&s)
                .ok_or_else(|| fail(turn, ArenaErrorKind::NoAction))?;
            let combat = rules
                .apply_action(&s, action)
                .map_err(|e| fail(turn, ArenaErrorKind::Action(e)))?;
            // Each side that owes picks chooses them from the same position, so neither sees the other's.
            let strikers = rules.strikers(&combat);
            let mut picks = [Assignment::new(), Assignment::new()];
            for (side, chosen) in Side::BOTH.into_iter().zip(&mut picks) {
                if strikers.choosers(side).next().is_some() {
                    *chosen = players[who(side)].choose_assignment(&combat, side);
                }
            }
            let (next, _) = rules
                .resolve_combat(&combat, &picks[0], &picks[1])
                .map_err(|e| fail(turn, ArenaErrorKind::Assignment(e)))?;
            if let Some(record) = record.as_mut() {
                record.push(action, picks).map_err(|_| fail(turn, ArenaErrorKind::Record))?;
            }
            s = next;
        }
    }
}

/// X's results over a match (spec 6.7).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// X's wins, draws and losses.
    pub results: [u32; 3],
    /// The same with X as Athens, then as Sparta.
    pub by_side: [[u32; 3]; 2],
    /// The games that ended on the centre, by annihilation, and at the round limit.
    pub endings: [u32; 3],
    /// The games drawn at the round limit.
    pub drawn: u32,
    /// The mean length of a game, in turns.
    pub mean_length: f64,
    /// X's score: a win counts 1 and a draw ½, over the games.
    pub score: f64,
    /// The half-width of the score's 95% interval: 1.96 standard errors of the per-game scores.
    pub interval: f64,
}

impl Report {
    /// X's results.
    pub fn tally(&self) -> Tally {
        let mut t = Tally::default();
        let mut turns = 0u64;
        for g in &self.games {
            let result = match g.outcome.winner {
                Some(winner) if winner == g.x_side => 0,
                None => 1,
                Some(_) => 2,
            };
            t.results[result] += 1;
            t.by_side[usize::from(g.x_side == Side::Sparta)][result] += 1;
            match g.outcome.reason {
                Reason::Centre => t.endings[0] += 1,
                Reason::Annihilation => t.endings[1] += 1,
                Reason::RoundLimit => {
                    t.endings[2] += 1;
                    t.drawn += u32::from(g.outcome.winner.is_none());
                }
                Reason::Time | Reason::Resignation => {}
            }
            turns += u64::from(g.turns);
        }
        if self.games.is_empty() {
            return t;
        }
        let [wins, draws, losses] = t.results.map(f64::from);
        let games = wins + draws + losses;
        let s = (wins + 0.5 * draws) / games;
        let square = |v: f64| v * v;
        // The sample variance of the per-game scores 1, ½ and 0.
        let variance = if games > 1.0 {
            (wins * square(1.0 - s) + draws * square(0.5 - s) + losses * square(s)) / (games - 1.0)
        } else {
            0.0
        };
        #[expect(clippy::cast_precision_loss, reason = "a sum of turns is far below 2⁵³")]
        let total_turns = turns as f64;
        t.mean_length = total_turns / games;
        t.score = s;
        t.interval = 1.96 * (variance / games).sqrt();
        t
    }
}

/// The Elo difference a score implies, `400 · log10(s / (1 − s))`, with `libm`'s log10 so that it is the
/// same on every platform: `None` at 0 or 1 and beyond, where it is infinite.
pub fn elo(score: f64) -> Option<f64> {
    (score > 0.0 && score < 1.0).then(|| 400.0 * libm::log10(score / (1.0 - score)))
}

impl Tally {
    /// The tally in words, with X named `x` (design-search 3.3): X's results, its score with the 95%
    /// interval and the Elo difference at the score and at both ends of the interval; its results with
    /// each side; then the endings and the mean length.
    pub fn describe(&self, x: &str) -> String {
        let [wins, draws, losses] = self.results;
        let noun =
            |n: u32, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let rating = |s: f64| match elo(s) {
            Some(e) => format!("{e:+.0}"),
            None if s <= 0.0 => "-inf".into(),
            None => "+inf".into(),
        };
        let record = |[w, d, l]: [u32; 3]| format!("{w}-{d}-{l}");
        let [centre, annihilation, limit] = self.endings;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "{x}  {}, {}, {}; score {:.3} ± {:.3} (95%); Elo {} ({} to {})",
            noun(wins, "win", "wins"),
            noun(draws, "draw", "draws"),
            noun(losses, "loss", "losses"),
            self.score,
            self.interval,
            rating(self.score),
            rating(self.score - self.interval),
            rating(self.score + self.interval),
        );
        let _ = writeln!(
            out,
            "  as Athens {}, as Sparta {}",
            record(self.by_side[0]),
            record(self.by_side[1])
        );
        let _ = write!(
            out,
            "endings: centre {centre}, annihilation {annihilation}, round limit {limit} ({} drawn); \
             mean length {:.1} turns",
            self.drawn, self.mean_length
        );
        out
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "the tallies are pinned exactly (spec 11.1)")]
mod tests {
    use super::{GameResult, Report, Tally, elo};
    use phalanx_core::{Outcome, Reason, Side};

    /// `n` games that X played as `x_side`, won by `winner` for `reason`, each `turns` long.
    fn games(
        n: usize,
        x_side: Side,
        winner: Option<Side>,
        reason: Reason,
        turns: u16,
    ) -> Vec<GameResult> {
        let outcome = Outcome { winner, reason };
        vec![GameResult { x_side, outcome, turns, record: None }; n]
    }

    /// 100 pairs: X wins 99 and loses 1 as Athens, and as Sparta wins 97, draws 1 and loses 2.
    fn example() -> Report {
        let (a, s) = (Side::Athens, Side::Sparta);
        let mut all = games(99, a, Some(a), Reason::Centre, 60);
        all.extend(games(1, a, Some(s), Reason::Annihilation, 40));
        all.extend(games(82, s, Some(s), Reason::Centre, 60));
        all.extend(games(2, s, Some(s), Reason::Annihilation, 40));
        all.extend(games(13, s, Some(s), Reason::RoundLimit, 120));
        all.extend(games(1, s, None, Reason::RoundLimit, 120));
        all.extend(games(2, s, Some(a), Reason::RoundLimit, 120));
        Report { games: all }
    }

    #[test]
    fn the_tally_counts_results_sides_and_endings() {
        let t = example().tally();
        assert_eq!(t.results, [196, 1, 3]);
        assert_eq!(t.by_side, [[99, 0, 1], [97, 1, 2]]);
        assert_eq!((t.endings, t.drawn), ([181, 3, 16], 1));
        // 181 · 60 + 3 · 40 + 16 · 120 = 12,900 turns over 200 games.
        assert_eq!(t.mean_length, 64.5);
        assert_eq!(t.score, 0.9825);
    }

    #[test]
    fn the_description() {
        assert_eq!(
            example().tally().describe("one-move"),
            "one-move  196 wins, 1 draw, 3 losses; score 0.983 ± 0.018 (95%); Elo +700 (+576 to +inf)\n  \
             as Athens 99-0-1, as Sparta 97-1-2\n\
             endings: centre 181, annihilation 3, round limit 16 (1 drawn); mean length 64.5 turns"
        );
    }

    #[test]
    fn even_and_one_sided_matches() {
        // Two draws: score ½ exactly, with no spread.
        let even = Report { games: games(2, Side::Athens, None, Reason::RoundLimit, 120) }.tally();
        assert_eq!((even.score, even.interval), (0.5, 0.0));
        assert!(even.describe("x").contains("score 0.500 ± 0.000 (95%); Elo +0 (+0 to +0)"));
        // One win and one loss: the per-game scores 1 and 0 have sample variance ½, so the interval is
        // 1.96 · √(½ / 2) = 0.98.
        let mut split = games(1, Side::Athens, Some(Side::Athens), Reason::Annihilation, 1);
        split.extend(games(1, Side::Sparta, Some(Side::Athens), Reason::Annihilation, 2));
        let split = Report { games: split }.tally();
        assert_eq!((split.score, split.interval), (0.5, 0.98));
        // Every game won: the score is 1, and the Elo difference infinite.
        let sweep =
            Report { games: games(4, Side::Athens, Some(Side::Athens), Reason::Centre, 30) };
        assert!(
            sweep
                .tally()
                .describe("x")
                .contains("score 1.000 ± 0.000 (95%); Elo +inf (+inf to +inf)")
        );
        let lost = Report { games: games(4, Side::Athens, Some(Side::Sparta), Reason::Centre, 30) };
        assert!(lost.tally().describe("x").contains("Elo -inf (-inf to -inf)"));
        assert_eq!(Report { games: Vec::new() }.tally(), Tally::default());
    }

    #[test]
    fn elo_differences() {
        assert_eq!(elo(0.5), Some(0.0));
        assert_eq!([0.0, 1.0, -0.1, 1.5].map(elo), [None; 4]);
        // 10:1 odds are 400 points.
        assert_eq!(elo(10.0 / 11.0).map(f64::round), Some(400.0));
    }
}
