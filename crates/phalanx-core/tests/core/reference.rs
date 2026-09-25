//! The engine against the simulator's recorded data (`tests/reference`, spec/working/design-m1.md §5).

use std::collections::BTreeSet;

use phalanx_core::{Action, Assignment, Dir, Ruleset, Side, State, Sym, Symmetric, WallLink};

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

/// Every combat of real play commutes with all twelve symmetries: the action that leads to it, its
/// strikers, the strike between every pair of neighbours, its wall links, and its resolution with the
/// recorded picks.
#[test]
fn every_reference_combat_is_equivariant() {
    let rules = Ruleset::default();
    let board = rules.board();
    let (mut combats, mut striking, mut choosing) = (0, 0, [0, 0]);
    for (line, before, cols) in turns(&rules) {
        let action: Action = rules.parse(cols[3]).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        let combat =
            rules.apply_action(&before, action).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        let [athens, sparta] = [(cols[4], Side::Athens), (cols[5], Side::Sparta)]
            .map(|(text, side)| assignment(&rules, text, side, line));
        let (next, report) = rules
            .resolve_combat(&combat, &athens, &sparta)
            .unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        let strikers = rules.strikers(&combat);
        combats += 1;
        striking += usize::from(!strikers.as_slice().is_empty());
        for (count, side) in choosing.iter_mut().zip(Side::BOTH) {
            *count += usize::from(strikers.choosers(side).next().is_some());
        }
        let pieces = || combat.pieces(Side::Athens).iter().chain(combat.pieces(Side::Sparta));
        for g in Sym::ALL {
            let image = combat.map(g, board);
            let applied = rules.apply_action(&before.map(g, board), action.map(g, board));
            assert_eq!(applied, Ok(image), "line {line}, {g:?}: apply");
            assert_eq!(
                rules.strikers(&image),
                strikers.map(g, board),
                "line {line}, {g:?}: strikers"
            );
            for p in pieces() {
                for t in Dir::ALL.into_iter().filter_map(|d| board.neighbour(p.tile, d)) {
                    assert_eq!(
                        rules.strike(&image, p.tile.map(g, board), t.map(g, board)),
                        rules.strike(&combat, p.tile, t).map(|x| x.map(g, board)),
                        "line {line}, {g:?}: strike"
                    );
                }
            }
            let mut direct: Vec<WallLink> = rules.walls(&image).collect();
            let mut mapped: Vec<WallLink> = rules.walls(&combat).map(|w| w.map(g, board)).collect();
            for links in [&mut direct, &mut mapped] {
                links.sort_unstable_by_key(|w| (w.left, w.right));
            }
            assert_eq!(direct, mapped, "line {line}, {g:?}: walls");
            assert_eq!(
                rules.resolve_combat(&image, &athens.map(g, board), &sparta.map(g, board)),
                Ok((next.map(g, board), report.map(g, board))),
                "line {line}, {g:?}: resolve"
            );
        }
    }
    // Counted independently in games.tsv, so the laws above cannot pass vacuously: the rows, the rows
    // with strikes, and the rows with each side's picks.
    assert_eq!((combats, striking, choosing), (15_341, 10_397, [475, 486]));
}
