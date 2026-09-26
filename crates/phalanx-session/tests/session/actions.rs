//! S2 and S3: playing an action, the gate while it is shown, and refusals.

use phalanx_core::{ActionError, Ruleset, Side};
use phalanx_session::{Next, Session, SessionError, Stage, Update};

use crate::{act, local};

#[test]
fn a_quiet_action_is_played_then_shown() {
    let rules = Ruleset::default();
    let mut s = Session::new(local()).unwrap();
    let update = s.submit_action(act("c2-c3:N")).unwrap();
    let played = update.played.unwrap();
    assert_eq!((played.side, played.action), (Side::Athens, act("c2-c3:N")));
    assert_eq!(
        rules.show(&played.board).to_string(),
        "A C 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHd2N4* AHe2N4* AHf2N4* AHc3N4 \
         SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*"
    );
    let report = update.revealed.unwrap();
    assert!(report.strikes().is_empty() && report.removed().is_empty(), "no one is in reach");
    assert_eq!(s.stage(), &Stage::Presenting(Next::Move));
    // Nothing is accepted while the interface shows the move.
    assert_eq!(s.submit_action(act("g8-g7:S")), Err(SessionError::WrongStage));
    assert_eq!(s.legal_actions().err(), Some(SessionError::WrongStage));
    assert_eq!(
        s.presentation_done(),
        Ok(Update { windows: Some([false, true]), ..Update::default() })
    );
    assert_eq!(s.stage(), &Stage::Move(Side::Sparta));
    assert!(s.record().ends_with("[Result \"*\"]\n1. c2-c3:N\n"));
    assert_eq!(s.presentation_done(), Err(SessionError::WrongStage), "nothing is being shown");
}

#[test]
fn an_illegal_action_is_refused_with_the_cores_reason() {
    let mut s = Session::new(local()).unwrap();
    let start = *s.state();
    assert_eq!(
        s.submit_action(act("c2-c3:S")),
        Err(SessionError::Action(ActionError::IllegalFacing))
    );
    assert_eq!(
        s.submit_action(act("a2-a1:S")),
        Err(SessionError::Action(ActionError::IllegalStep))
    );
    assert_eq!(
        s.submit_action(act("d8:SW")),
        Err(SessionError::Action(ActionError::NoPiece)),
        "Sparta's piece in Athens' window"
    );
    assert_eq!((s.state(), s.stage()), (&start, &Stage::Move(Side::Athens)), "nothing changed");
}
