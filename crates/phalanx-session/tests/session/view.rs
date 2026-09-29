//! S10: what a view holds: the pieces by id, the last action and the moves.

use phalanx_core::{Ruleset, Side};
use phalanx_session::{Config, Session, Viewer};

use crate::{Q39_E5_FALLS, act, local, picks};

#[test]
fn a_view_names_every_piece_and_follows_it() {
    let rules = Ruleset::default();
    let b = rules.board();
    let t = |n: &str| b.parse_tile(n).unwrap();
    let mut s = Session::new(local()).unwrap();
    let start = s.view(Viewer::Both);
    let named: Vec<(String, Option<u8>)> = Side::BOTH
        .iter()
        .flat_map(|&side| start.state.pieces(side).to_vec())
        .map(|p| (b.name(p.tile).to_string(), start.ids.of(p.tile)))
        .collect();
    let expected: Vec<(String, Option<u8>)> = [
        "a1", "b1", "c1", "d1", "e1", "a2", "b2", "c2", "d2", "e2", "f2", "d8", "e8", "f8", "g8",
        "h8", "i8", "e9", "f9", "g9", "h9", "i9",
    ]
    .iter()
    .zip(0..)
    .map(|(n, id)| ((*n).to_string(), Some(id)))
    .collect();
    assert_eq!(named, expected);
    assert_eq!((start.last, start.moves.len(), start.undoable), (None, 0, false));
    s.submit_action(act("c2-c3:N")).unwrap();
    let v = s.view(Viewer::Both);
    assert_eq!((v.ids.of(t("c3")), v.ids.of(t("c2"))), (Some(7), None), "the id follows its piece");
    assert_eq!(
        (v.last, v.moves, v.undoable),
        (Some((Side::Athens, act("c2-c3:N"))), vec!["1. c2-c3:N".to_string()], true)
    );
}

#[test]
fn a_two_tile_step_takes_its_id_two_tiles() {
    let rules = Ruleset::default();
    let b = rules.board();
    let t = |n: &str| b.parse_tile(n).unwrap();
    let mut s = Session::new(local()).unwrap();
    s.submit_action(act("c2-d4:N")).unwrap();
    s.presentation_done().unwrap();
    s.submit_action(act("g8-f6:S")).unwrap();
    let v = s.view(Viewer::Both);
    assert_eq!((v.ids.of(t("d4")), v.ids.of(t("c2"))), (Some(7), None), "Athens' c2");
    assert_eq!((v.ids.of(t("f6")), v.ids.of(t("g8"))), (Some(14), None), "Sparta's g8");
    assert_eq!(v.moves, ["1. c2-d4:N", "2. g8-f6:S"]);
}

#[test]
fn a_view_forgets_the_fallen_and_keeps_ids_through_undo() {
    let rules = Ruleset::default();
    let t = |n: &str| rules.board().parse_tile(n).unwrap();
    let mut s = Session::new(Config { position: Some(Q39_E5_FALLS.into()), ..local() }).unwrap();
    assert_eq!(
        (s.view(Viewer::Both).ids.of(t("g5")), s.view(Viewer::Both).ids.of(t("e5"))),
        (Some(5), Some(6))
    );
    s.submit_action(act("g5-g6:NW")).unwrap();
    s.presentation_done().unwrap();
    s.submit_assignment(Side::Athens, picks("A: g6>f6")).unwrap();
    s.submit_assignment(Side::Sparta, picks("S: e5>e4")).unwrap();
    let v = s.view(Viewer::Side(Side::Sparta));
    assert_eq!((v.ids.of(t("g6")), v.ids.of(t("e5"))), (Some(5), None), "e5 fell");
    assert_eq!(v.last, Some((Side::Athens, act("g5-g6:NW"))));
    assert_eq!(v.moves, ["23. g5-g6:NW [A: g6>f6] [S: e5>e4] xe5"], "its line marks the fall");
    s.undo().unwrap();
    assert_eq!(s.view(Viewer::Both).ids.of(t("e5")), Some(6), "undo brings e5 back with its id");
}
