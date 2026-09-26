//! S4 to S6: the gate before an assignment, commit then reveal, and assignment errors.

use phalanx_core::{AssignmentError, Group, Ruleset, Side};
use phalanx_session::{Config, Next, Session, SessionError, Stage, Update};

use crate::{Q39, act, local, picks};

/// The worked example after `action`, shown and waiting for picks.
fn assigning(action: &str) -> Session {
    let mut s = Session::new(Config { position: Some(Q39.into()), ..local() }).unwrap();
    s.submit_action(act(action)).unwrap();
    s.presentation_done().unwrap();
    s
}

#[test]
fn the_move_is_shown_before_anyone_chooses() {
    let mut s = Session::new(Config { position: Some(Q39.into()), ..local() }).unwrap();
    let update = s.submit_action(act("g5-g6:NW")).unwrap();
    assert!(update.played.is_some() && update.revealed.is_none(), "the combat waits for the picks");
    assert_eq!(s.stage(), &Stage::Presenting(Next::Assign));
    assert_eq!(s.submit_assignment(Side::Athens, picks("A: g6>f6")), Err(SessionError::WrongStage));
    assert_eq!(
        s.presentation_done(),
        Ok(Update { windows: Some([true, true]), ..Update::default() })
    );
    assert_eq!(s.stage(), &Stage::Assign { owes: [true, true], commits: [None, None] });
}

#[test]
fn picks_are_revealed_together_when_both_sides_have_locked_in() {
    let rules = Ruleset::default();
    let b = rules.board();
    let t = |n: &str| b.parse_tile(n).unwrap();
    let mut s = assigning("g5-g6:NW");
    assert_eq!(
        s.submit_assignment(Side::Athens, picks("A: g6>f6")),
        Ok(Update { locked: Some(Side::Athens), ..Update::default() })
    );
    let update = s.submit_assignment(Side::Sparta, picks("S: e5>e4")).unwrap();
    assert_eq!(update.locked, Some(Side::Sparta));
    let report = update.revealed.unwrap();
    let strikes: Vec<(String, String, Group, u8)> = report
        .strikes()
        .iter()
        .map(|x| {
            (b.name(x.attacker).to_string(), b.name(x.defender).to_string(), x.group, x.attack)
        })
        .collect();
    let strike = |a: &str, d: &str, g, n| (a.to_string(), d.to_string(), g, n);
    // Attack in half-points: e5 strikes at 3, on the centre and supported by f6 and, behind it, g7.
    assert_eq!(
        strikes,
        [
            strike("d4", "e5", Group::Front, 2),
            strike("e4", "e5", Group::Front, 2),
            strike("e5", "e4", Group::Front, 6),
            strike("g6", "f6", Group::Side, 2),
            strike("g7", "g6", Group::Front, 2),
        ]
    );
    assert!(report.removed().is_empty(), "e5 takes 1 and lives");
    assert_eq!(s.state().piece_at(t("e5")).map(|(_, p)| p.health), Some(1));
    assert_eq!(s.state().piece_at(t("e4")).map(|(_, p)| p.health), Some(3));
    assert_eq!(s.state().piece_at(t("f6")).map(|(_, p)| p.health), Some(3));
    assert_eq!(s.stage(), &Stage::Presenting(Next::Move));
    assert!(s.record().ends_with("23. g5-g6:NW [A: g6>f6] [S: e5>e4]\n"));
}

#[test]
fn picks_that_do_not_fit_are_refused() {
    let b = Ruleset::default();
    let t = |n: &str| b.board().parse_tile(n).unwrap();
    let mut s = assigning("g5-g6:NW");
    assert_eq!(
        s.submit_assignment(Side::Athens, picks("A: g6>e8")),
        Err(SessionError::Assignment(AssignmentError::BadTarget {
            side: Side::Athens,
            striker: t("g6"),
            target: t("e8"),
        }))
    );
    s.submit_assignment(Side::Athens, picks("A: g6>f6")).unwrap();
    assert_eq!(
        s.submit_assignment(Side::Athens, picks("A: g6>g7")),
        Err(SessionError::AlreadyLocked(Side::Athens))
    );
    // Facing SW, g6 has only f6 in front: Athens has nothing to choose, and Sparta's picks alone reveal.
    let mut s = assigning("g5-g6:SW");
    assert_eq!(s.stage(), &Stage::Assign { owes: [false, true], commits: [None, None] });
    assert_eq!(
        s.submit_assignment(Side::Athens, picks("A: g6>f6")),
        Err(SessionError::NothingToAssign(Side::Athens))
    );
    let update = s.submit_assignment(Side::Sparta, picks("S: e5>d4")).unwrap();
    assert!(update.revealed.is_some());
}
