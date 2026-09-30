//! The authority's replies and events for each request (design-m2-m3 section 3.4, X3). Pieces are
//! named by identifier: numbered from 0 in canonical order at the start, Athens first.

use phalanx_wasm::{Authority, Out, Refusal};

const DATE: &str = "2026-09-26";

/// The worked example (spec 3.9), Athens to move.
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

const WRONG_STAGE: &str = "the game is not at a stage that accepts this request";

/// A local test game from `position`, or from the start.
fn game(position: Option<&str>) -> Authority {
    let mut a = Authority::default();
    assert_eq!(a.new_game(DATE.into(), position.map(String::from)).reply, Ok("null".into()));
    a
}

/// The type of each event, in order.
fn kinds(out: &Out) -> Vec<&str> {
    fn kind(event: &str) -> Option<&str> {
        event.strip_prefix(r#"{"type":""#)?.split('"').next()
    }
    out.events.iter().map(|e| kind(e).unwrap_or("?")).collect()
}

/// A request that succeeded: its reply and events.
fn ok(reply: &str, events: Vec<String>) -> Out {
    Out { reply: Ok(reply.into()), events }
}

/// A refusal: its code and message, and no events.
fn refused(code: &'static str, message: &str) -> Out {
    Out { reply: Err(Refusal { code, message: message.into() }), events: Vec::new() }
}

/// A piece as the protocol writes it, its bonuses last: breadth's armor, and the attack from depth and
/// the centre, in half-points.
fn piece(
    id: u8,
    side: &str,
    tile: &str,
    facing: u8,
    health: u8,
    breadth: u8,
    attack: u8,
) -> String {
    format!(
        r#"{{"id":{id},"side":"{side}","tile":"{tile}","facing":{facing},"health":{health},"breadth":{breadth},"attack":{attack}}}"#
    )
}

/// A board's fields as the protocol writes them.
fn fields(pieces: &[String], walls: &str, supports: &str) -> String {
    format!(r#""pieces":[{}],"walls":{walls},"supports":{supports}"#, pieces.join(","))
}

/// A view event for both sides under the standard rules: the board's fields, then `rest` from the stage
/// on.
fn view(turn: u16, to_act: &str, points: &str, board: &str, rest: &str) -> String {
    format!(
        concat!(
            r#"{{"type":"view","view":{{"you":"both","radius":4,"roundLimit":60,"pointsToWin":5,"#,
            r#""turn":{},"toAct":"{}","points":{},{},{}}}}}"#
        ),
        turn, to_act, points, board, rest
    )
}

/// The move tree as views carry it: each node's parent, its turn line with its marks, and the side of
/// each hoplite that fell, in the marks' order; then the game's line through it.
fn tree_with(lines: &[(&str, &str)], main: &str) -> String {
    let mut nodes = vec![r#"{"parent":null,"line":null,"fell":[]}"#.to_string()];
    nodes.extend(
        lines.iter().map(|(line, fell)| format!(r#"{{"parent":0,"line":"{line}","fell":{fell}}}"#)),
    );
    format!(r#""tree":{{"nodes":[{}],"main":{main}}}"#, nodes.join(","))
}

/// The move tree, with turns in which nothing fell.
fn tree(lines: &[&str], main: &str) -> String {
    tree_with(&lines.iter().map(|line| (*line, "[]")).collect::<Vec<_>>(), main)
}

/// Every wall at the start: each of the four rows, Athens' and then Sparta's, links its neighbours.
const START_WALLS: &str = concat!(
    "[[0,1],[1,2],[2,3],[3,4],[5,6],[6,7],[7,8],[8,9],[9,10],",
    "[12,11],[13,12],[14,13],[15,14],[16,15],[18,17],[19,18],[20,19],[21,20]]"
);

/// Every support at the start: each hoplite in a back row supports the one or two in front of it.
const START_SUPPORTS: &str = concat!(
    "[[0,5],[1,6],[0,6],[2,7],[1,7],[3,8],[2,8],[4,9],[3,9],[4,10],",
    "[17,11],[17,12],[18,12],[18,13],[19,13],[19,14],[20,14],[20,15],[21,15],[21,16]]"
);

/// The start's pieces in identifier order, each with its side, tile, breadth and attack: every hoplite
/// is walled, and those in front are supported (spec 3.4).
const START_PIECES: [(&str, &str, u8, u8); 22] = [
    ("A", "a1", 1, 0),
    ("A", "b1", 2, 0),
    ("A", "c1", 2, 0),
    ("A", "d1", 2, 0),
    ("A", "e1", 1, 0),
    ("A", "a2", 1, 1),
    ("A", "b2", 2, 2),
    ("A", "c2", 2, 2),
    ("A", "d2", 2, 2),
    ("A", "e2", 2, 2),
    ("A", "f2", 1, 1),
    ("S", "d8", 1, 1),
    ("S", "e8", 2, 2),
    ("S", "f8", 2, 2),
    ("S", "g8", 2, 2),
    ("S", "h8", 2, 2),
    ("S", "i8", 1, 1),
    ("S", "e9", 1, 0),
    ("S", "f9", 2, 0),
    ("S", "g9", 2, 0),
    ("S", "h9", 2, 0),
    ("S", "i9", 1, 0),
];

/// A piece of the start, by identifier.
fn start_piece(id: u8) -> String {
    let (side, tile, breadth, attack) = START_PIECES[usize::from(id)];
    piece(id, side, tile, if side == "A" { 0 } else { 3 }, 4, breadth, attack)
}

/// The start: Athens on a1 to e1 and a2 to f2 facing N, Sparta on d8 to i8 and e9 to i9 facing S.
fn start() -> String {
    let pieces: Vec<String> = (0..22).map(start_piece).collect();
    fields(&pieces, START_WALLS, START_SUPPORTS)
}

/// The worked example's supports (spec 3.9): b3 supports c4, f6 supports e5, and g7 supports f6.
const Q39_SUPPORTS: &str = "[[0,2],[9,6],[10,9]]";

/// Athens in the worked example after `g5-g6:NW`, with e4's health: g5's identifier, 5, is now on g6.
/// c4 has breadth 1 and depth ½, d4 breadth 2, e4 breadth 1.
fn q39_athens(e4: u8) -> [String; 6] {
    [
        piece(0, "A", "b3", 0, 4, 0, 0),
        piece(1, "A", "f3", 0, 4, 0, 0),
        piece(2, "A", "c4", 0, 4, 1, 1),
        piece(3, "A", "d4", 0, 3, 2, 0),
        piece(4, "A", "e4", 0, e4, 1, 0),
        piece(5, "A", "g6", 5, 4, 0, 0),
    ]
}

/// Sparta in the worked example with e5's and f6's health: e5 has attack 2, from depth 1 and the centre,
/// c6 and d6 breadth 1, and f6 depth ½.
fn q39_sparta(e5: u8, f6: u8) -> [String; 6] {
    [
        piece(6, "S", "e5", 3, e5, 0, 4),
        piece(7, "S", "c6", 3, 4, 1, 0),
        piece(8, "S", "d6", 3, 4, 1, 0),
        piece(9, "S", "f6", 3, f6, 0, 1),
        piece(10, "S", "g7", 3, 4, 0, 0),
        piece(11, "S", "e8", 3, 3, 0, 0),
    ]
}

/// The worked example's board after `g5-g6:NW`, before any damage. c4, d4 and e4 stand in one wall,
/// c6 and d6 in another.
fn q39_played() -> String {
    fields(&[q39_athens(4), q39_sparta(2, 4)].concat(), "[[2,3],[3,4],[8,7]]", Q39_SUPPORTS)
}

#[test]
fn every_request_needs_a_game() {
    let mut a = Authority::default();
    let none = refused("no-game", "no game has started");
    assert_eq!(a.legal_actions(None), none);
    assert_eq!(a.preview("c2-c3:N", None), none);
    assert_eq!(a.position(0), none);
    assert_eq!(a.explore(0, "c2-c3:N", &[], &[]), none);
    assert_eq!(a.submit_action("c2-c3:N"), none);
    assert_eq!(a.submit_assignment("A", &[5, 9]), none);
    assert_eq!(a.presentation_done(), none);
    assert_eq!(a.undo(), none);
    assert_eq!(a.export_record(), none);
}

#[test]
fn a_new_game_sends_its_view_and_opens_its_record() {
    let mut a = Authority::default();
    let rest = format!(
        r#""stage":{{"kind":"move","side":"A"}},"last":null,"moves":[],{},"undoable":false"#,
        tree(&[], "[0]")
    );
    let first = view(1, "A", "[0,0]", &start(), &rest);
    assert_eq!(a.new_game(DATE.into(), None), ok("null", vec![first]));
    let record = concat!(
        r#""[Game \"Phalanx\"]\n[Ruleset \"phalanx-v4\"]\n[Date \"2026-09-26\"]\n"#,
        r#"[Athens \"Human\"]\n[Sparta \"Human\"]\n[Clock \"off\"]\n[Result \"*\"]\n""#
    );
    assert_eq!(a.export_record(), ok(record, Vec::new()));
}

#[test]
fn a_game_that_cannot_start_leaves_the_current_one() {
    let mut a = game(None);
    assert_eq!(a.submit_action("c2-c3:N").reply, Ok("null".into()));
    let record = a.export_record();
    assert_eq!(
        a.new_game(DATE.into(), Some("nonsense".into())),
        refused("bad-config", "the start position is not valid notation (byte 0)")
    );
    assert_eq!(
        a.new_game("2026\"09".into(), None),
        refused("bad-config", "the Date label has a character a record cannot hold")
    );
    assert_eq!(
        a.new_game(DATE.into(), Some("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1".into())),
        refused("bad-config", "the start position does not await an action")
    );
    assert_eq!(a.export_record(), record);
}

#[test]
fn a_two_tile_step_is_played_and_outlined_by_its_two_tiles() {
    let mut a = game(None);
    let out = a.submit_action("c2-d4:N");
    assert!(
        out.events[0].starts_with(r#"{"type":"played","side":"A","action":"c2-d4:N","piece":7,"#),
        "{}",
        out.events[0]
    );
    let view = kinds(&out).iter().position(|&k| k == "view").map(|at| &out.events[at]);
    let view = view.expect("a view");
    assert!(view.contains(r#""last":{"from":"c2","to":"d4"}"#), "{view}");
}

#[test]
fn a_quiet_action_is_played_revealed_and_viewed() {
    let mut a = game(None);
    // c2 (7) has left its row: b2 and d2 no longer stand side by side, and each lost a flank. On c3, it
    // is supported by b2, which a1 and b1 support: depth 1½.
    let moved = [
        piece(5, "A", "a2", 0, 4, 1, 1),
        piece(6, "A", "b2", 0, 4, 1, 2),
        piece(8, "A", "d2", 0, 4, 1, 2),
        piece(9, "A", "e2", 0, 4, 2, 2),
        piece(10, "A", "f2", 0, 4, 1, 1),
        piece(7, "A", "c3", 0, 4, 0, 3),
    ];
    let pieces: Vec<String> =
        (0..5).map(start_piece).chain(moved).chain((11..22).map(start_piece)).collect();
    let walls = START_WALLS.replace("[6,7],[7,8],", "");
    let supports = START_SUPPORTS.replace("[2,7],[1,7],", "").replace("[4,10],", "[4,10],[6,7],");
    let board = fields(&pieces, &walls, &supports);
    let moved = format!(
        r#""last":{{"from":"c2","to":"c3"}},"moves":["1. c2-c3:N"],{},"undoable":true"#,
        tree(&["1. c2-c3:N"], "[0,1]")
    );
    assert_eq!(
        a.submit_action("c2-c3:N"),
        ok(
            "null",
            vec![
                format!(
                    r#"{{"type":"played","side":"A","action":"c2-c3:N","piece":7,"board":{{{board}}}}}"#
                ),
                format!(
                    r#"{{"type":"reveal","strikes":[],"hits":[],"removed":[],"scored":null,"board":{{{board}}}}}"#
                ),
                view(
                    2,
                    "S",
                    "[0,0]",
                    &board,
                    &format!(r#""stage":{{"kind":"presenting"}},{moved}"#)
                ),
            ]
        )
    );
    assert_eq!(
        a.presentation_done(),
        ok(
            "null",
            vec![view(
                2,
                "S",
                "[0,0]",
                &board,
                &format!(r#""stage":{{"kind":"move","side":"S"}},{moved}"#)
            )]
        )
    );
    let actions = a.legal_actions(None).reply.unwrap();
    assert_eq!(actions.matches(r#"{"n":"#).count(), 221, "Sparta's start mirrors Athens'");
}

#[test]
fn a_preview_shows_the_board_after_the_action_and_its_combat() {
    let a = game(Some(Q39));
    // Attack in half-points.
    let strikes = concat!(
        r#"{"attacker":3,"defender":6,"group":"front","attack":2},"#,
        r#"{"attacker":4,"defender":6,"group":"front","attack":2},"#,
        r#"{"attacker":10,"defender":5,"group":"front","attack":2}"#
    );
    // e5 chooses between e4 (front-left, facing S) and d4, striking at 3 from the centre with f6 and g7
    // behind it; g6 chooses between f6 and g7.
    let options = concat!(
        r#"{"striker":6,"targets":[{"attacker":6,"defender":4,"group":"front","attack":6},"#,
        r#"{"attacker":6,"defender":3,"group":"front","attack":6}]},"#,
        r#"{"striker":5,"targets":[{"attacker":5,"defender":9,"group":"side","attack":2},"#,
        r#"{"attacker":5,"defender":10,"group":"front","attack":2}]}"#
    );
    let ranges = concat!(
        r#"{"defender":3,"min":0,"max":0},{"defender":4,"min":0,"max":1},"#,
        r#"{"defender":6,"min":1,"max":1},{"defender":9,"min":0,"max":1},"#,
        r#"{"defender":5,"min":0,"max":0},{"defender":10,"min":0,"max":0}"#
    );
    let preview = format!(
        r#"{{{},"strikes":[{strikes}],"options":[{options}],"ranges":[{ranges}]}}"#,
        q39_played()
    );
    assert_eq!(a.preview("g5-g6:NW", None), ok(&preview, Vec::new()));
    assert_eq!(
        a.preview("g5-g6:NW", Some(0)),
        ok(&preview, Vec::new()),
        "the game is at its start"
    );
}

#[test]
fn a_combat_waits_for_the_picks_then_reveals_them_together() {
    let mut a = game(Some(Q39));
    let played = q39_played();
    let out = a.submit_action("g5-g6:NW");
    assert_eq!(kinds(&out), ["played", "view"], "no reveal while picks are owed");
    assert_eq!(
        out.events[0],
        format!(
            r#"{{"type":"played","side":"A","action":"g5-g6:NW","piece":5,"board":{{{played}}}}}"#
        )
    );
    assert!(
        out.events[1].contains(r#""stage":{"kind":"presenting"},"last":{"from":"g5","to":"g6"}"#)
    );

    let out = a.presentation_done();
    assert_eq!(kinds(&out), ["view"]);
    let assign = r#""stage":{"kind":"assign","owes":[true,true],"locked":[false,false],"commits":[null,null],"combat":{"#;
    assert!(out.events[0].contains(&format!("{assign}{played},")), "{}", out.events[0]);

    let out = a.submit_assignment("A", &[5, 9]);
    assert_eq!((&out.reply, kinds(&out)), (&Ok("null".into()), vec!["view"]));
    assert!(
        out.events[0].contains(r#""locked":[true,false],"commits":[[[5,9]],null]"#),
        "a local game shows both sides' picks"
    );

    let out = a.submit_assignment("S", &[6, 4]);
    let after =
        fields(&[q39_athens(3), q39_sparta(1, 3)].concat(), "[[2,3],[3,4],[8,7]]", Q39_SUPPORTS);
    // Strikes and hits are named as the pieces stood. e5 (6) takes 1 and lives; e4 (4) takes 1 from e5,
    // on the centre; f6 (9) takes 1.
    let strikes = concat!(
        r#"{"attacker":3,"defender":6,"group":"front","attack":2},"#,
        r#"{"attacker":4,"defender":6,"group":"front","attack":2},"#,
        r#"{"attacker":6,"defender":4,"group":"front","attack":6},"#,
        r#"{"attacker":5,"defender":9,"group":"side","attack":2},"#,
        r#"{"attacker":10,"defender":5,"group":"front","attack":2}"#
    );
    let hits = concat!(
        r#"{"defender":4,"damage":1},{"defender":6,"damage":1},"#,
        r#"{"defender":9,"damage":1},{"defender":5,"damage":0}"#
    );
    let line = "23. g5-g6:NW [A: g6>f6] [S: e5>e4]";
    assert_eq!(
        out,
        ok(
            "null",
            vec![
                format!(
                    r#"{{"type":"reveal","strikes":[{strikes}],"hits":[{hits}],"removed":[],"scored":null,"board":{{{after}}}}}"#
                ),
                view(
                    24,
                    "S",
                    "[1,2]",
                    &after,
                    &format!(
                        r#""stage":{{"kind":"presenting"}},"last":{{"from":"g5","to":"g6"}},"moves":["{line}"],{},"undoable":true"#,
                        tree(&[line], "[0,1]")
                    )
                ),
            ]
        )
    );
    let record = a.export_record().reply.unwrap();
    assert!(record.ends_with(&format!(r#"[Position \"{Q39}\"]\n{line}\n""#)), "{record}");
}

#[test]
fn picks_are_refused_with_their_reason() {
    let mut a = game(Some(Q39));
    a.submit_action("g5-g6:NW");
    assert_eq!(a.submit_assignment("A", &[5, 9]), refused("wrong-stage", WRONG_STAGE));
    a.presentation_done();
    assert_eq!(a.submit_assignment("X", &[5, 9]), refused("bad-request", r#""X" is not a side"#));
    assert_eq!(
        a.submit_assignment("A", &[5, 9, 5]),
        refused("bad-request", "the identifiers do not come in pairs")
    );
    assert_eq!(
        a.submit_assignment("A", &[5, 99]),
        refused("bad-assignment", "no piece has the identifier 99")
    );
    assert_eq!(
        a.submit_assignment("A", &[5, 9, 5, 10]),
        refused("bad-assignment", "striker 5 is picked twice")
    );
    assert_eq!(
        a.submit_assignment("A", &[5, 11]),
        refused("bad-assignment", "the picks do not fit the combat")
    );
    assert_eq!(a.submit_assignment("A", &[5, 9]).reply, Ok("null".into()));
    assert_eq!(
        a.submit_assignment("A", &[5, 10]),
        refused("already-locked", "Athens has already locked in")
    );
    // Facing SW, g6 has only f6 in front: Athens has nothing to choose.
    let mut a = game(Some(Q39));
    a.submit_action("g5-g6:SW");
    a.presentation_done();
    assert_eq!(
        a.submit_assignment("A", &[]),
        refused("nothing-to-assign", "Athens has no choice to make")
    );
    // Seventeen strikers: more picks than an assignment holds, and the 22 hoplites of the start can
    // name that many.
    let mut a = game(None);
    let seventeen: Vec<u32> = (0..17).flat_map(|id| [id, 21]).collect();
    assert_eq!(
        a.submit_assignment("A", &seventeen),
        refused("bad-assignment", "there are too many picks")
    );
}

#[test]
fn actions_are_refused_with_their_reason() {
    let mut a = game(None);
    assert_eq!(a.submit_action("zzz"), refused("bad-notation", r#""zzz" is not an action"#));
    assert_eq!(
        a.preview("c2-c5:N", None),
        refused("bad-notation", r#""c2-c5:N" is not an action"#)
    );
    let illegal = refused("illegal-action", "the action is not legal");
    assert_eq!(a.submit_action("c2-c3:S"), illegal);
    assert_eq!(a.preview("d8:SW", None), illegal, "Sparta's piece in Athens' window");
    assert_eq!(a.presentation_done(), refused("wrong-stage", WRONG_STAGE));
    a.submit_action("c2-c3:N");
    for out in [a.legal_actions(None), a.preview("g8-g7:S", None), a.submit_action("g8-g7:S")] {
        assert_eq!(
            out,
            refused("wrong-stage", WRONG_STAGE),
            "nothing is taken while the move is shown"
        );
    }
}

#[test]
fn the_game_over_event_follows_the_final_view() {
    // A lone rear strike, attack 1, does 2: e5's last 2 health.
    let mut a = game(Some("A M 7 0-0 AHe6N4 SHe5S2"));
    let before =
        fields(&[piece(0, "A", "e6", 3, 4, 0, 0), piece(1, "S", "e5", 3, 2, 0, 2)], "[]", "[]");
    let after = fields(&[piece(0, "A", "e6", 3, 4, 0, 0)], "[]", "[]");
    let over = r#""stage":{"kind":"over","result":"A","reason":"annihilation"}"#;
    assert_eq!(
        a.submit_action("e6:S"),
        ok(
            "null",
            vec![
                format!(
                    r#"{{"type":"played","side":"A","action":"e6:S","piece":0,"board":{{{before}}}}}"#
                ),
                format!(
                    r#"{{"type":"reveal","strikes":[{{"attacker":0,"defender":1,"group":"rear","attack":2}}],"hits":[{{"defender":1,"damage":2}}],"removed":[1],"scored":null,"board":{{{after}}}}}"#
                ),
                view(
                    7,
                    "A",
                    "[0,0]",
                    &after,
                    &format!(
                        r#"{over},"last":{{"from":"e6","to":"e6"}},"moves":["7. e6:S xe5"],{},"undoable":true"#,
                        tree_with(&[("7. e6:S xe5", r#"["S"]"#)], "[0,1]")
                    )
                ),
                r#"{"type":"gameOver","result":"A","reason":"annihilation"}"#.into(),
            ]
        )
    );
    let ended = refused("game-over", "the game is over");
    assert_eq!(a.legal_actions(None), ended);
    assert_eq!(a.preview("e6:N", None), ended);
    assert_eq!(a.submit_action("e6:N"), ended);
    assert_eq!(a.submit_assignment("A", &[]), ended);
    assert_eq!(a.presentation_done(), ended);
    // A local game can still take the last action back; the move stays in the tree.
    let out = a.undo();
    assert_eq!(kinds(&out), ["view"]);
    let rest = format!(
        r#""stage":{{"kind":"move","side":"A"}},"last":null,"moves":[],{},"undoable":false}}}}"#,
        tree_with(&[("7. e6:S xe5", r#"["S"]"#)], "[0]")
    );
    assert!(out.events[0].ends_with(&rest), "{}", out.events[0]);
}

#[test]
fn centre_points_the_round_limit_and_the_last_picks_end_games_too() {
    let mut a = game(Some("S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4"));
    let out = a.submit_action("i8:SW");
    let board = fields(
        &[
            piece(0, "A", "a2", 0, 4, 0, 0),
            piece(1, "A", "e5", 0, 4, 0, 2),
            piece(2, "S", "h8", 3, 4, 1, 0),
            piece(3, "S", "i8", 4, 4, 1, 0),
        ],
        // i8, turned one corner in toward h8, forms a wall with it (spec 3.3).
        "[[3,2]]",
        "[]",
    );
    assert_eq!(kinds(&out), ["played", "reveal", "view", "gameOver"]);
    assert_eq!(
        out.events[1],
        format!(
            r#"{{"type":"reveal","strikes":[],"hits":[],"removed":[],"scored":"A","board":{{{board}}}}}"#
        )
    );
    assert_eq!(out.events[3], r#"{"type":"gameOver","result":"A","reason":"centre"}"#);
    // The point Athens scores at turn 21's scoring moment ends turn 20's line.
    assert!(out.events[2].contains(r#""moves":["20. i8:SW +A"]"#), "{}", out.events[2]);
    assert!(out.events[2].contains(&tree(&["20. i8:SW +A"], "[0,1]")), "{}", out.events[2]);

    // Level on points and pieces when the last turn ends: a draw.
    let mut a = game(Some("S M 120 0-0 AHa2N4 SHi8S4"));
    let out = a.submit_action("i8:SW");
    assert_eq!(kinds(&out), ["played", "reveal", "view", "gameOver"]);
    assert!(
        out.events[2].contains(r#""stage":{"kind":"over","result":"D","reason":"round-limit"}"#)
    );
    assert_eq!(out.events[3], r#"{"type":"gameOver","result":"D","reason":"round-limit"}"#);

    // e5 (1) chooses e6's side or f6's rear, and f5 strikes f6's rear for 2: choosing e6 (3) kills both
    // Spartans at the reveal, and only Athens had a choice to make.
    let mut a = game(Some("A M 7 0-0 AHa2N4 AHe5N4 AHf5N4 SHe6NE1 SHf6N1"));
    a.submit_action("a2:NE");
    a.presentation_done();
    let out = a.submit_assignment("A", &[1, 3]);
    assert_eq!(kinds(&out), ["reveal", "view", "gameOver"]);
    assert!(out.events[0].contains(r#""removed":[3,4],"scored":null"#), "{}", out.events[0]);
    assert_eq!(out.events[2], r#"{"type":"gameOver","result":"A","reason":"annihilation"}"#);
    // Both falls end the line, in tile order, each with its side.
    let line = "7. a2:NE [A: e5>e6] xe6 xf6";
    assert!(out.events[1].contains(&format!(r#""moves":["{line}"]"#)), "{}", out.events[1]);
    assert!(
        out.events[1].contains(&tree_with(&[(line, r#"["S","S"]"#)], "[0,1]")),
        "{}",
        out.events[1]
    );
}

#[test]
fn a_turn_line_names_each_hoplite_that_fell_and_whose_it_was() {
    // e4, on its last health, steps onto the centre between two Spartans: d4 strikes its rear, at 1
    // against armor −1, for 2, and it strikes e6's front, at 2 from the centre against armor 1, for 1.
    // Both fall, the Athenian that just moved first in tile order, and nobody holds the centre.
    let mut a = game(Some("A M 9 0-0 AHa1N4 AHe4N1 SHd4N4 SHe6S1 SHi9S4"));
    let out = a.submit_action("e4-e5:N");
    assert_eq!(kinds(&out), ["played", "reveal", "view"]);
    let line = "9. e4-e5:N xe5 xe6";
    assert!(out.events[2].contains(&format!(r#""moves":["{line}"]"#)), "{}", out.events[2]);
    let tree = tree_with(&[(line, r#"["A","S"]"#)], "[0,1]");
    assert!(out.events[2].contains(&tree), "{}", out.events[2]);
}

#[test]
fn undo_takes_back_the_last_action() {
    let mut a = game(None);
    assert_eq!(a.undo(), refused("nothing-to-undo", "there is no action to take back"));
    a.submit_action("c2-c3:N");
    a.presentation_done();
    // The move taken back stays in the tree, off the game's line.
    let rest = format!(
        r#""stage":{{"kind":"move","side":"A"}},"last":null,"moves":[],{},"undoable":false"#,
        tree(&["1. c2-c3:N"], "[0]")
    );
    assert_eq!(a.undo(), ok("null", vec![view(1, "A", "[0,0]", &start(), &rest)]));
}

/// The worked example's board before its turn 23: c4, d4 and e4 in one wall, c6 and d6 in another.
fn q39_start() -> String {
    let mut athens = q39_athens(4);
    athens[5] = piece(5, "A", "g5", 0, 4, 0, 0);
    fields(&[athens, q39_sparta(2, 4)].concat(), "[[2,3],[3,4],[8,7]]", Q39_SUPPORTS)
}

#[test]
fn every_position_of_the_game_can_be_looked_at() {
    let mut a = game(Some(Q39));
    a.submit_action("g5-g6:NW");
    a.presentation_done();
    a.submit_assignment("A", &[5, 9]);
    a.submit_assignment("S", &[6, 4]);
    let start = format!(
        r#"{{"turn":23,"toAct":"A","points":[1,2],{},"last":null,"over":null}}"#,
        q39_start()
    );
    assert_eq!(a.position(0), ok(&start, Vec::new()));
    let after =
        fields(&[q39_athens(3), q39_sparta(1, 3)].concat(), "[[2,3],[3,4],[8,7]]", Q39_SUPPORTS);
    let reached = format!(
        r#"{{"turn":24,"toAct":"S","points":[1,2],{after},"last":{{"from":"g5","to":"g6"}},"over":null}}"#
    );
    assert_eq!(a.position(1), ok(&reached, Vec::new()));
    // The positions before stay open while the game goes on.
    let at_start = a.legal_actions(Some(0)).reply.unwrap();
    assert_eq!(at_start.matches(r#"{"n":"#).count(), 98);
    assert!(at_start.contains(r#"{"n":"g5-g6:NW","piece":5,"to":"g6","facing":5}"#));
    let missing = refused("no-node", "no position of the move tree has that number");
    assert_eq!(a.position(2), missing);
    assert_eq!(a.legal_actions(Some(2)), missing);
    assert_eq!(a.preview("g5-g6:NW", Some(2)), missing);
    // A finished position says how the game ended there.
    let mut a = game(Some("A M 7 0-0 AHe6N4 SHe5S2"));
    a.submit_action("e6:S");
    let over = a.position(1).reply.unwrap();
    assert!(
        over.ends_with(
            r#""last":{"from":"e6","to":"e6"},"over":{"result":"A","reason":"annihilation"}}"#
        ),
        "{over}"
    );
}

#[test]
fn a_variation_branches_from_any_position_and_says_where_it_went() {
    let mut a = game(Some(Q39));
    // g6 strikes g7 instead, and e5 strikes d4: identifiers as the pieces stand after the action.
    let out = a.explore(0, "g5-g6:NW", &[5, 10], &[6, 3]);
    assert_eq!(out.reply, Ok("1".into()));
    assert_eq!(kinds(&out), ["view"]);
    let branch = tree(&["23. g5-g6:NW [A: g6>g7] [S: e5>d4]"], "[0]");
    assert!(
        out.events[0].contains(&format!(r#""moves":[],{branch},"undoable":false"#)),
        "{}",
        out.events[0]
    );
    assert_eq!(
        a.explore(0, "g5-g6:NW", &[5, 10], &[6, 3]).reply,
        Ok("1".into()),
        "the same turn follows it"
    );
    let next = a.legal_actions(Some(1)).reply.unwrap();
    // e5 takes 1 from d4 and e4 whatever the picks, and lives: Sparta's first action is e5's.
    assert!(next.starts_with(r#"[{"n":"e5:N","piece":6,"to":"e5","facing":0},"#), "{next}");
    assert_eq!(
        a.explore(9, "g5-g6:NW", &[], &[]),
        refused("no-node", "no position of the move tree has that number")
    );
    assert_eq!(a.explore(0, "zzz", &[], &[]), refused("bad-notation", r#""zzz" is not an action"#));
    assert_eq!(
        a.explore(0, "g5-g6:NW", &[5, 99], &[]),
        refused("bad-assignment", "no piece has the identifier 99")
    );
    assert_eq!(
        a.explore(0, "g5-g6:NW", &[], &[]),
        refused("bad-assignment", "the picks do not fit the combat")
    );
    assert_eq!(
        a.explore(0, "b3-c4:N", &[], &[]),
        refused("illegal-action", "the action is not legal")
    );
}

#[test]
fn a_request_leaves_as_one_json_text() {
    let out = ok("[1]", vec![r#"{"type":"view"}"#.into(), r#"{"type":"gameOver"}"#.into()]);
    assert_eq!(out.json(), r#"{"ok":[1],"events":[{"type":"view"},{"type":"gameOver"}]}"#);
    assert_eq!(
        refused("no-game", "say \"hi\"").json(),
        r#"{"err":{"code":"no-game","message":"say \"hi\""},"events":[]}"#
    );
}
