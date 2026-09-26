//! S1: starting a game.

use phalanx_core::{RecordErrorKind, Ruleset, Side, State};
use phalanx_session::{Config, ConfigError, Session, Stage};

use crate::{Q39, local};

#[test]
fn a_game_starts_with_athens_to_move() {
    let rules = Ruleset::default();
    let s = Session::new(local()).unwrap();
    assert_eq!(s.stage(), &Stage::Move(Side::Athens));
    assert_eq!(
        rules.show(s.state()).to_string(),
        "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* \
         SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*"
    );
    let actions: Vec<String> =
        s.legal_actions().unwrap().map(|a| rules.show(&a).to_string()).collect();
    assert_eq!(actions.len(), 221);
    assert_eq!((actions[0].as_str(), actions[220].as_str()), ("a1:NE", "f2-h4:NW"));
    assert_eq!(
        s.record(),
        "[Game \"Phalanx\"]\n[Ruleset \"phalanx-v2\"]\n[Date \"2026-09-26\"]\n[Athens \"Human\"]\n\
         [Sparta \"Human\"]\n[Clock \"off\"]\n[Result \"*\"]\n"
    );
}

#[test]
fn a_local_game_can_start_from_a_position() {
    let s = Session::new(Config { position: Some(Q39.into()), ..local() }).unwrap();
    assert_eq!(s.state().turn(), 23);
    assert!(s.record().ends_with(&format!("[Result \"*\"]\n[Position \"{Q39}\"]\n")));
}

#[test]
fn a_bad_start_is_refused() {
    let rules = Ruleset::default();
    let unreadable = Session::new(Config { position: Some("A M 23".into()), ..local() });
    assert_eq!(
        unreadable.err(),
        Some(ConfigError::Position(rules.parse::<State>("A M 23").unwrap_err()))
    );
    let pending = Q39.replacen("A M", "A C", 1);
    let combat = Session::new(Config { position: Some(pending), ..local() });
    assert_eq!(combat.err(), Some(ConfigError::Record(RecordErrorKind::Start)));
}
