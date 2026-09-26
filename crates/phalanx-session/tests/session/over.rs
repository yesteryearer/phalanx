//! S8: the game ends when the rules end it.

use phalanx_core::{Outcome, Reason, Side};
use phalanx_session::{Config, Session, SessionError, Stage};

use crate::{act, local, picks};

fn from(position: &str) -> Session {
    Session::new(Config { position: Some(position.into()), ..local() }).unwrap()
}

#[test]
fn a_fifth_centre_point_ends_the_game() {
    let won = Outcome { winner: Some(Side::Athens), reason: Reason::Centre };
    let mut s = from("S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4");
    assert_eq!(s.submit_action(act("i8:SW")).unwrap().over, Some(won));
    assert_eq!(s.stage(), &Stage::Over(won));
    assert!(s.record().contains("[Result \"A\"]\n[Reason \"centre\"]\n"));
    assert_eq!(s.submit_action(act("e5:NE")), Err(SessionError::GameOver));
    assert_eq!(s.presentation_done(), Err(SessionError::GameOver));
    assert_eq!(s.legal_actions().err(), Some(SessionError::GameOver));
}

#[test]
fn annihilation_ends_the_game_at_once_or_at_the_reveal() {
    let athens = Outcome { winner: Some(Side::Athens), reason: Reason::Annihilation };
    // A rear strike of 2 takes e5's last 2 health.
    let mut s = from("A M 7 0-0 AHe6N4 SHe5S2");
    assert_eq!(s.submit_action(act("e6:S")).unwrap().over, Some(athens));
    // Both walls strike for 1 and all four hoplites fall; a2 is left standing.
    let mut s = from("A M 7 0-0 AHa2N4 AHd4N1 AHe4N1 SHd5S1 SHe5S1");
    s.submit_action(act("a2:NE")).unwrap();
    s.presentation_done().unwrap();
    s.submit_assignment(Side::Athens, picks("A: d4>d5")).unwrap();
    let update = s.submit_assignment(Side::Sparta, picks("S: e5>e4")).unwrap();
    assert_eq!(update.over, Some(athens));
    assert_eq!(s.stage(), &Stage::Over(athens));
    assert_eq!(s.submit_assignment(Side::Athens, picks("A: d4>d5")), Err(SessionError::GameOver));
}
