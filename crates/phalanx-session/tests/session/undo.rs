//! S9: taking back actions in local test games.

use phalanx_core::{Ruleset, Side};
use phalanx_session::{Config, Session, SessionError, Stage, Update};

use crate::{Q39, act, local, picks};

const START: &str = "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* \
     SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*";

#[test]
fn undo_takes_back_one_action_at_a_time() {
    let rules = Ruleset::default();
    let mut s = Session::new(local()).unwrap();
    for action in ["c2-c3:N", "g8-g7:S"] {
        s.submit_action(act(action)).unwrap();
        s.presentation_done().unwrap();
    }
    assert_eq!(s.undo(), Ok(Update { windows: Some([false, true]), ..Update::default() }));
    assert_eq!(s.stage(), &Stage::Move(Side::Sparta));
    assert!(s.record().ends_with("[Result \"*\"]\n1. c2-c3:N\n"));
    s.undo().unwrap();
    assert_eq!(
        (rules.show(s.state()).to_string(), s.stage()),
        (START.into(), &Stage::Move(Side::Athens))
    );
    assert_eq!(s.undo(), Err(SessionError::NothingToUndo));
}

#[test]
fn undo_during_an_assignment_forgets_the_picks() {
    let rules = Ruleset::default();
    let mut s = Session::new(Config { position: Some(Q39.into()), ..local() }).unwrap();
    s.submit_action(act("g5-g6:NW")).unwrap();
    s.presentation_done().unwrap();
    s.submit_assignment(Side::Athens, picks("A: g6>f6")).unwrap();
    s.undo().unwrap();
    assert_eq!(
        (rules.show(s.state()).to_string(), s.stage()),
        (Q39.into(), &Stage::Move(Side::Athens))
    );
    s.submit_action(act("g5-g6:NW")).unwrap();
    s.presentation_done().unwrap();
    assert_eq!(s.stage(), &Stage::Assign { owes: [true, true], commits: [None, None] });
}

#[test]
fn undo_reopens_a_finished_game() {
    let mut s = Session::new(Config {
        position: Some("S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4".into()),
        ..local()
    })
    .unwrap();
    s.submit_action(act("i8:SW")).unwrap();
    s.undo().unwrap();
    assert_eq!(s.stage(), &Stage::Move(Side::Sparta));
    assert!(
        s.record()
            .ends_with("[Result \"*\"]\n[Position \"S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4\"]\n")
    );
}

#[test]
fn undo_is_only_for_games_that_allow_it() {
    let mut s = Session::new(Config { undo: false, ..local() }).unwrap();
    s.submit_action(act("c2-c3:N")).unwrap();
    assert_eq!(s.undo(), Err(SessionError::UndoDisabled));
}
