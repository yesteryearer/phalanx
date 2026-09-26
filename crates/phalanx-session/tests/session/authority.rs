//! What the authority reads from a session: the rules, previews, and identifiers after an action.

use phalanx_core::{ActionError, Ruleset, State};
use phalanx_session::{Config, Session, SessionError, Viewer};

use crate::{Q39, act, local};

#[test]
fn a_preview_is_offered_while_an_action_is_owed() {
    let rules = Ruleset::default();
    let q39: State = rules.parse(Q39).unwrap();
    let mut s = Session::new(Config { position: Some(Q39.into()), ..local() }).unwrap();
    assert_eq!(s.rules(), &rules);
    assert_eq!(s.preview(act("g5-g6:NW")), Ok(rules.preview(&q39, act("g5-g6:NW")).unwrap()));
    assert_eq!(s.preview(act("b3-c4:N")), Err(SessionError::Action(ActionError::IllegalStep)));
    s.submit_action(act("g5-g6:NW")).unwrap();
    assert_eq!(s.preview(act("g5-g6:NW")), Err(SessionError::WrongStage));
}

#[test]
fn identifiers_follow_the_moving_piece_before_any_damage() {
    let rules = Ruleset::default();
    let t = |n: &str| rules.board().parse_tile(n).unwrap();
    let s = Session::new(Config { position: Some(Q39.into()), ..local() }).unwrap();
    let ids = s.view(Viewer::Both).ids;
    let after = ids.after(act("g5-g6:NW"), rules.board());
    assert_eq!((after.of(t("g6")), after.of(t("g5")), after.of(t("e5"))), (Some(5), None, Some(6)));
    assert_eq!(ids.after(act("g5:NE"), rules.board()), ids, "a turn in place moves nothing");
}
