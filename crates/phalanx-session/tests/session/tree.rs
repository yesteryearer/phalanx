//! The move tree (spec 9.3): the main line is the game as played, and variations branch from any position
//! in a local game, or in any game once it is over.

use phalanx_core::{ActionError, Assignment, AssignmentError, Ruleset, Side, State, Turn};
use phalanx_session::{Config, Session, SessionError, Stage};

use crate::{Q39, act, local, picks};

fn from(position: &str, undo: bool) -> Session {
    Session::new(Config { position: Some(position.into()), undo, ..local() }).unwrap()
}

/// The worked example's turn 23, played out: g5-g6:NW, Athens g6>f6, Sparta e5>e4.
fn play_turn_23(s: &mut Session) {
    s.submit_action(act("g5-g6:NW")).unwrap();
    s.presentation_done().unwrap();
    s.submit_assignment(Side::Athens, picks("A: g6>f6")).unwrap();
    s.submit_assignment(Side::Sparta, picks("S: e5>e4")).unwrap();
}

#[test]
fn the_main_line_follows_the_game_turn_by_turn() {
    let mut s = from(Q39, true);
    assert_eq!((s.main_line(), s.tree().nodes().len()), (&[0][..], 1));
    s.submit_action(act("g5-g6:NW")).unwrap();
    s.presentation_done().unwrap();
    s.submit_assignment(Side::Athens, picks("A: g6>f6")).unwrap();
    assert_eq!(s.main_line(), [0], "a turn whose picks are still owed is not in the tree");
    s.submit_assignment(Side::Sparta, picks("S: e5>e4")).unwrap();
    assert_eq!(s.main_line(), [0, 1]);
    let node = s.tree().node(1).unwrap();
    assert_eq!((node.parent, node.state, &node.ids), (Some(0), *s.state(), s.ids()));
    let turn = Turn { action: act("g5-g6:NW"), picks: [picks("A: g6>f6"), picks("S: e5>e4")] };
    assert_eq!(node.turn.map(|(t, _)| t), Some(turn));
    // A turn with nothing to choose resolves at once, and joins the main line at once.
    let mut s = Session::new(local()).unwrap();
    let report = s.submit_action(act("c2-c3:N")).unwrap().revealed.unwrap();
    assert_eq!(s.main_line(), [0, 1]);
    let quiet = Turn { action: act("c2-c3:N"), picks: [Assignment::new(); 2] };
    assert_eq!(s.tree().node(1).unwrap().turn, Some((quiet, report)));
}

#[test]
fn an_undone_turn_stays_as_a_variation_and_rejoins_the_main_line_if_played_again() {
    let mut s = Session::new(local()).unwrap();
    s.submit_action(act("c2-c3:N")).unwrap();
    assert_eq!(s.main_line(), [0, 1]);
    s.undo().unwrap();
    assert_eq!((s.main_line(), s.tree().nodes().len()), (&[0][..], 2));
    assert_eq!(s.tree().node(0).unwrap().children, [1]);
    s.submit_action(act("c2-c3:N")).unwrap();
    assert_eq!((s.main_line(), s.tree().nodes().len()), (&[0, 1][..], 2));
    // Taking back a turn whose picks were still owed leaves the tree as it was.
    let mut s = from(Q39, true);
    s.submit_action(act("g5-g6:NW")).unwrap();
    s.presentation_done().unwrap();
    s.submit_assignment(Side::Athens, picks("A: g6>f6")).unwrap();
    s.undo().unwrap();
    assert_eq!((s.main_line(), s.tree().nodes().len()), (&[0][..], 1));
}

#[test]
fn a_local_game_can_branch_from_any_position_without_touching_the_game() {
    let mut s = from(Q39, true);
    let variation = [picks("A: g6>g7"), picks("S: e5>d4")];
    assert_eq!(s.explore(0, act("g5-g6:NW"), variation), Ok(1));
    assert_eq!((s.main_line(), s.stage()), (&[0][..], &Stage::Move(Side::Athens)));
    // The game's own turn 23 picks differently, so it is a branch of its own.
    play_turn_23(&mut s);
    assert_eq!(s.main_line(), [0, 2]);
    assert_eq!(s.tree().node(0).unwrap().children, [1, 2]);
    assert_eq!(s.explore(0, act("g5-g6:NW"), variation), Ok(1), "the same turn follows its branch");
    assert_eq!(s.explore(9, act("g5-g6:NW"), variation), Err(SessionError::NoNode));
    assert!(matches!(
        s.explore(0, act("g5-g6:NW"), [Assignment::new(); 2]),
        Err(SessionError::Assignment(AssignmentError::Missing { .. }))
    ));
    assert_eq!(
        s.explore(0, act("b3-c4:N"), [Assignment::new(); 2]),
        Err(SessionError::Action(ActionError::IllegalStep))
    );
}

#[test]
fn a_game_against_the_computer_can_be_explored_only_once_it_is_over() {
    let mut s = from("S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4", false);
    assert_eq!(s.explore(0, act("h8:SW"), [Assignment::new(); 2]), Err(SessionError::LiveGame));
    s.submit_action(act("i8:SW")).unwrap();
    assert!(matches!(s.stage(), Stage::Over(_)));
    assert_eq!(s.explore(0, act("h8:SW"), [Assignment::new(); 2]), Ok(2));
    assert_eq!(s.main_line(), [0, 1]);
}

#[test]
fn every_position_offers_its_legal_actions_and_previews() {
    let rules = Ruleset::default();
    let q39: State = rules.parse(Q39).unwrap();
    let mut s = from(Q39, true);
    let at_start: Vec<_> = s.node_actions(0).unwrap().collect();
    assert_eq!(at_start, rules.legal_actions(&q39).collect::<Vec<_>>());
    assert_eq!(at_start.len(), 98);
    assert_eq!(
        s.node_preview(0, act("g5-g6:NW")),
        Ok(rules.preview(&q39, act("g5-g6:NW")).unwrap())
    );
    assert!(s.node_actions(1).is_err_and(|e| e == SessionError::NoNode));
    assert_eq!(s.node_preview(1, act("g5-g6:NW")), Err(SessionError::NoNode));
    // The positions of the main line stay open to look at while the game goes on.
    play_turn_23(&mut s);
    assert_eq!(
        s.node_preview(0, act("b3-c4:N")),
        Err(SessionError::Action(ActionError::IllegalStep))
    );
    assert_eq!(s.node_actions(1).unwrap().count(), rules.legal_actions(s.state()).count());
}
