//! Opening books (design-gumbel 9): random short openings from the ruleset's start, the position each
//! reaches, Diogenes' value of a position, and an opening as the notation writes it. A book is a list of
//! openings, each a sequence of decisions, so that a game started from one still replays from the start.

use phalanx_ai::{Heuristic, Phalanx};
use phalanx_core::{Phase, Ruleset, Side, State};
use phalanx_search::{Game, Node, Search, Settings, SplitMix64};

use crate::record::{Decision, RecordError};

/// A count as a draw's bound.
fn bound(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// A random opening of up to `plies` decisions from the ruleset's start, drawn with a generator seeded
/// with `seed`: at a move, a legal action drawn uniformly in the rules' order; at a joint pick, each side's
/// option drawn uniformly. Shorter where the game ends first. Returns the decisions and the position they
/// reach.
pub fn random_opening(rules: &Ruleset, seed: u64, plies: u32) -> (Vec<Decision>, State) {
    let game = Phalanx::new(rules.clone());
    let mut rng = SplitMix64::new(seed);
    let mut s = rules.initial();
    let mut decisions = Vec::new();
    let mut actions = Vec::new();
    for _ in 0..plies {
        let next = match game.node(&s) {
            Node::Over(_) => break,
            Node::Move(_) => {
                game.actions(&s, &mut actions);
                let drawn = usize::try_from(rng.below(bound(actions.len()))).unwrap_or(0);
                let Some(&action) = actions.get(drawn) else { break };
                decisions.push(Decision::Action(action));
                game.play(&s, action)
            }
            Node::Joint([n0, n1]) => {
                let picks = [n0, n1].map(|n| u32::try_from(rng.below(u64::from(n))).unwrap_or(0));
                decisions.push(Decision::Picks(picks));
                game.play_joint(&s, picks)
            }
        };
        let Some(position) = next else {
            decisions.pop();
            break;
        };
        s = position;
    }
    (decisions, s)
}

/// The position `decisions` reach from the ruleset's start.
///
/// # Errors
/// The first decision the rules refuse, with its number.
pub fn position_after(rules: &Ruleset, decisions: &[Decision]) -> Result<State, RecordError> {
    let game = Phalanx::new(rules.clone());
    let mut s = rules.initial();
    for (ply, decision) in (0u32..).zip(decisions) {
        s = match *decision {
            Decision::Action(action) => game.play(&s, action),
            Decision::Picks(picks) => game.play_joint(&s, picks),
        }
        .ok_or(RecordError::Illegal(ply))?;
    }
    Ok(s)
}

/// Whether a game can start from `s`, as the arena requires: it awaits a move, so it is neither in a
/// combat nor over.
pub fn awaits_move(s: &State) -> bool {
    s.phase() == Phase::Move
}

/// Diogenes v0.1's value of `s` to Athens (design-gumbel 9): his search at `simulations` under his
/// defaults, the heuristic at the leaves, drawing with a generator seeded with `seed`. `None` if the search
/// stopped, which the plain game never makes it do.
pub fn diogenes_value(rules: &Ruleset, s: &State, simulations: u32, seed: u64) -> Option<f32> {
    let game = Phalanx::new(rules.clone());
    let mut search: Search<Phalanx> = Search::new(Settings { simulations, ..Settings::default() });
    let mut heuristic = Heuristic::default();
    search.run(&game, s, &mut heuristic, &mut SplitMix64::new(seed)).ok()?;
    Some(search.value())
}

/// `decisions` as the notation writes them from the ruleset's start, a space between: an action as the
/// rules show it, such as `b2-d3:N`, and a joint pick as both sides' picks as the rules show them, Athens'
/// first, in brackets with a `|` between, such as `[A: d5>c5|S:]` where Sparta had nothing to pick.
///
/// # Errors
/// A decision the rules refuse, with its number.
pub fn notation(rules: &Ruleset, decisions: &[Decision]) -> Result<String, RecordError> {
    let game = Phalanx::new(rules.clone());
    let mut s = rules.initial();
    let mut words = Vec::with_capacity(decisions.len());
    for (ply, decision) in (0u32..).zip(decisions) {
        let next = match *decision {
            Decision::Action(action) => {
                words.push(rules.show(&action).to_string());
                game.play(&s, action)
            }
            Decision::Picks(picks) => {
                let [athens, sparta] = [Side::Athens, Side::Sparta].map(|side| {
                    let option = picks[side as usize];
                    game.assignment(&s, side, option)
                        .map(|picks| rules.show(&(side, picks)).to_string())
                        .unwrap_or_default()
                });
                words.push(format!("[{athens}|{sparta}]"));
                game.play_joint(&s, picks)
            }
        };
        s = next.ok_or(RecordError::Illegal(ply))?;
    }
    Ok(words.join(" "))
}
