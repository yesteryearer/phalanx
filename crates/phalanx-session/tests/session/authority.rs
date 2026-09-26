//! What the authority reads from a session: the rules, previews, and identifiers after an action.

use phalanx_core::{ActionError, Ruleset, State};
use phalanx_session::{Config, Session, SessionError, Viewer};

use crate::{Q39, Q39_E5_FALLS, act, local, picks};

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

#[test]
fn identifiers_name_their_tiles_both_ways() {
    let rules = Ruleset::default();
    let t = |n: &str| rules.board().parse_tile(n).unwrap();
    let mut s = Session::new(Config { position: Some(Q39_E5_FALLS.into()), ..local() }).unwrap();
    assert_eq!(s.ids(), &s.view(Viewer::Both).ids);
    let ids = s.ids();
    assert_eq!(
        (ids.tile_of(5), ids.tile_of(11), ids.tile_of(12)),
        (Some(t("g5")), Some(t("e8")), None)
    );
    s.submit_action(act("g5-g6:NW")).unwrap();
    assert_eq!(s.ids().tile_of(5), Some(t("g6")), "the identifier follows its piece");
    s.presentation_done().unwrap();
    s.submit_assignment(phalanx_core::Side::Athens, picks("A: g6>f6")).unwrap();
    s.submit_assignment(phalanx_core::Side::Sparta, picks("S: e5>e4")).unwrap();
    assert_eq!((s.ids().tile_of(6), s.ids().of(t("e5"))), (None, None), "e5 fell");
}
