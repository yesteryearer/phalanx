//! The engine against the simulator's recorded data (`tests/reference`, spec/working/design-m1.md §5).

use std::collections::BTreeSet;

use phalanx_core::{Action, Ruleset, State, Sym, Symmetric};

const POSITIONS: &str = include_str!("../../../../tests/reference/positions.tsv");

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
