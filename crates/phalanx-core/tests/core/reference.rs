//! The engine against the simulator's recorded data (`tests/reference`, spec 11.2). The simulator plays
//! v1's rules, so its combat outcomes are no longer checked; its legal-action sets and its plies' positions,
//! actions and picks depend only on movement and targeting, which rules v2 left unchanged.

use std::collections::BTreeSet;

use phalanx_core::{Action, Assignment, Ruleset, Side, State, Sym, Symmetric};

use crate::laws;
use crate::support::rng::Ply;

const POSITIONS: &str = include_str!("../../../../tests/reference/positions.tsv");
const GAMES: &str = include_str!("../../../../tests/reference/games.tsv");

/// v1's start, six a side, where every reference game began.
const V1_START: &str =
    "A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4";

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
/// recorded position, or v1's start for a game's first row.
fn turns(rules: &Ruleset) -> impl Iterator<Item = (usize, State, Vec<&'static str>)> + '_ {
    let start: State = rules.parse(V1_START).unwrap_or_else(|e| panic!("v1's start: {e:?}"));
    let mut game = "";
    let mut before = start;
    rows(GAMES, 8).map(move |(line, cols)| {
        if cols[0] != game {
            game = cols[0];
            before = start;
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
fn recorded(rules: &Ruleset) -> impl Iterator<Item = (usize, Ply)> + '_ {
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
