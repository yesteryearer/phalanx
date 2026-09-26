//! The engine against the simulator's recorded data (`tests/reference`, spec/working/design-m1.md §5).

use std::collections::BTreeSet;

use phalanx_core::{Action, Assignment, CombatReport, Group, Ruleset, Side, State, Sym, Symmetric};

use crate::laws;
use crate::support::rng::Ply;

const POSITIONS: &str = include_str!("../../../../tests/reference/positions.tsv");
const GAMES: &str = include_str!("../../../../tests/reference/games.tsv");

/// Every data row, with its 1-based line number and its tab-separated columns.
fn rows(data: &'static str, columns: usize) -> impl Iterator<Item = (usize, Vec<&'static str>)> {
    data.lines().enumerate().filter(|(_, line)| !line.starts_with('#')).map(move |(i, line)| {
        let cols: Vec<&str> = line.split('\t').collect();
        assert_eq!(cols.len(), columns, "line {}: {} columns", i + 1, cols.len());
        (i + 1, cols)
    })
}

fn positions(rules: &Ruleset) -> Vec<(usize, State, &'static str)> {
    rows(POSITIONS, 4)
        .map(|(line, cols)| {
            let state = rules.parse(cols[2]).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
            (line, state, cols[3])
        })
        .collect()
}

/// Every recorded turn of the reference games, with the position it starts from: the previous row's
/// recorded position, or the start for a game's first row.
fn turns(rules: &Ruleset) -> impl Iterator<Item = (usize, State, Vec<&'static str>)> + '_ {
    let mut game = "";
    let mut before = rules.initial();
    rows(GAMES, 8).map(move |(line, cols)| {
        if cols[0] != game {
            game = cols[0];
            before = rules.initial();
        }
        let start = before;
        before = rules.parse(cols[7]).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        (line, start, cols)
    })
}

/// A recorded assignment column: empty, or `side`'s picks in canonical notation.
fn assignment(rules: &Ruleset, text: &str, side: Side, line: usize) -> Assignment {
    if text.is_empty() {
        return Assignment::new();
    }
    let parsed = rules
        .parse::<(Side, Assignment)>(text)
        .unwrap_or_else(|e| panic!("line {line}: {text}: {e:?}"));
    assert_eq!(parsed.0, side, "line {line}: {text}");
    assert_eq!(rules.show(&parsed).to_string(), text, "line {line}: round trip");
    parsed.1
}

/// Every recorded turn, played through the engine with the recorded picks: its line, and the ply.
pub(crate) fn recorded(rules: &Ruleset) -> impl Iterator<Item = (usize, Ply)> + '_ {
    turns(rules).map(|(line, before, cols)| {
        let action: Action = rules.parse(cols[3]).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        let combat =
            rules.apply_action(&before, action).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        let picks = [(cols[4], Side::Athens), (cols[5], Side::Sparta)]
            .map(|(text, side)| assignment(rules, text, side, line));
        let (after, report) = rules
            .resolve_combat(&combat, &picks[0], &picks[1])
            .unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        (line, Ply { before, action, combat, picks, after, report })
    })
}

#[test]
fn reference_legal_action_sets_match() {
    let rules = Ruleset::default();
    let all = positions(&rules);
    assert!(all.len() >= 1_700, "only {} positions", all.len());
    for (line, state, expected) in &all {
        let ours: Vec<String> =
            rules.legal_actions(state).map(|a| rules.show(&a).to_string()).collect();
        assert_eq!(ours.join(" "), *expected, "line {line}");
    }
}

#[test]
fn legal_actions_are_equivariant_on_every_reference_position() {
    let rules = Ruleset::default();
    let board = rules.board();
    for (line, state, _) in positions(&rules) {
        for g in Sym::ALL {
            let mapped: BTreeSet<u16> =
                rules.legal_actions(&state).map(|a| a.map(g, board).index()).collect();
            let image = state.map(g, board);
            let direct: BTreeSet<u16> = rules.legal_actions(&image).map(Action::index).collect();
            assert_eq!(mapped, direct, "line {line}, {g:?}");
        }
    }
}

/// Every ply of real play obeys the ply laws: equivariance under all twelve symmetries, and a preview
/// that foretells its combat.
#[test]
fn every_reference_ply_obeys_the_laws() {
    let rules = Ruleset::default();
    let (mut plies, mut striking, mut choosing) = (0, 0, [0, 0]);
    for (line, ply) in recorded(&rules) {
        let at = format!("line {line}");
        laws::assert_equivariant(&rules, &ply, &at);
        laws::assert_preview_foretells(&rules, &ply, &at);
        let strikers = rules.strikers(&ply.combat);
        plies += 1;
        striking += usize::from(!strikers.as_slice().is_empty());
        for (count, side) in choosing.iter_mut().zip(Side::BOTH) {
            *count += usize::from(strikers.choosers(side).next().is_some());
        }
    }
    // Counted independently in games.tsv, so the laws cannot pass vacuously: the rows, the rows with
    // strikes, and the rows with each side's picks.
    assert_eq!((plies, striking, choosing), (15_341, 10_397, [475, 486]));
}

/// A combat's strikes in the reference format, `att>def:<F|S|R><damage>`, in attacker order.
fn strikes_text(rules: &Ruleset, report: &CombatReport) -> String {
    let b = rules.board();
    let group = |g| match g {
        Group::Front => 'F',
        Group::Side => 'S',
        Group::Rear => 'R',
    };
    let strikes: Vec<String> = report
        .strikes()
        .iter()
        .map(|s| {
            format!("{}>{}:{}{}", b.name(s.attacker), b.name(s.defender), group(s.group), s.damage)
        })
        .collect();
    strikes.join(" ")
}

/// The end-to-end proof (design-m1 §5): every turn of the 250 reference games replays through the
/// engine exactly, from the legal-action count and the notation of every action and pick to each
/// strike and the position after.
#[test]
fn reference_games_replay_exactly() {
    let rules = Ruleset::default();
    let mut failures: Vec<String> = Vec::new();
    // Each game with its number of turns and its last recorded position.
    let mut games: Vec<(&str, usize, &str)> = Vec::new();
    for (line, before, cols) in turns(&rules) {
        let [game, turn, legal, action, athens, sparta, strikes, after] = cols[..] else {
            panic!("line {line}: columns");
        };
        match games.last_mut() {
            Some((g, n, last)) if *g == game => {
                *n += 1;
                *last = after;
            }
            _ => games.push((game, 1, after)),
        }
        let played = games.last().map_or(0, |&(_, n, _)| n);
        let mut check = |what: &str, expected: &str, actual: String| {
            if actual != expected {
                failures.push(format!(
                    "line {line} ({game}, turn {turn}), {what}: expected {expected:?}, got {actual:?}"
                ));
            }
        };
        check("turn", turn, played.to_string());
        check("legal actions", legal, rules.legal_actions(&before).count().to_string());
        let parsed: Action = rules.parse(action).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        check("action notation", action, rules.show(&parsed).to_string());
        let [athens, sparta] = [(athens, Side::Athens), (sparta, Side::Sparta)]
            .map(|(text, side)| assignment(&rules, text, side, line));
        match rules
            .apply_action(&before, parsed)
            .map(|c| rules.resolve_combat(&c, &athens, &sparta))
        {
            Ok(Ok((next, report))) => {
                check("strikes", strikes, strikes_text(&rules, &report));
                check("position", after, rules.show(&next).to_string());
            }
            Ok(Err(e)) => check("resolve", "", format!("{e:?}")),
            Err(e) => check("apply", "", format!("{e:?}")),
        }
        let recorded: State = rules.parse(after).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        check("position notation", after, rules.show(&recorded).to_string());
    }
    let shown = failures.len().min(20);
    assert!(
        failures.is_empty(),
        "{} failures; the first {shown}:\n{}",
        failures.len(),
        failures[..shown].join("\n")
    );
    // Counted independently in games.tsv: games, each profile, turns, and how the games ended.
    let profile = |p: char| games.iter().filter(|g| g.0.starts_with(p)).count();
    let played: usize = games.iter().map(|g| g.1).sum();
    assert_eq!((games.len(), profile('c'), profile('a'), played), (250, 125, 125, 15_341));
    let ended = |reason: &str| games.iter().filter(|g| g.2.ends_with(reason)).count();
    assert_eq!((ended(" centre"), ended(" annihilation")), (109, 141), "every game ends");
}
