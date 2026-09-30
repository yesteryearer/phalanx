//! The messages the authority sends (design-m2-m3 section 3.2), as JSON. Pieces are named by their
//! identifiers and tiles by their names; the interface computes no rule from them.

use core::fmt::Write;

use phalanx_core::{
    Action, CombatReport, Group, Marks, Outcome, Phase, Preview, Ruleset, Side, State, Strike, Tile,
};
use phalanx_session::{Ids, Node, Seen, Tree, View, Viewer};

use crate::json::Json;

/// The protocol's letter for a side.
const fn letter(side: Side) -> &'static str {
    match side {
        Side::Athens => "A",
        Side::Sparta => "S",
    }
}

/// A piece's identifier; -1 would mark a piece the session failed to name, which the tests rule out.
fn id(ids: &Ids, tile: Tile) -> i64 {
    ids.of(tile).map_or(-1, i64::from)
}

/// The result of a game: the winner's letter, or D for a draw.
const fn result(outcome: Outcome) -> &'static str {
    match outcome.winner {
        Some(side) => letter(side),
        None => "D",
    }
}

/// The tile an action ends on: the one it steps to, or the piece's own for a turn in place.
fn destination(rules: &Ruleset, action: Action) -> Tile {
    action.to(rules.board()).unwrap_or(action.piece())
}

/// A tile's name.
fn name(rules: &Ruleset, tile: Tile) -> String {
    rules.board().name(tile).to_string()
}

/// A count or a node's number, as JSON writes it.
fn number(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// Writes a move as its origin and destination tiles. The last move is outlined by its tiles (spec
/// 9.6), which stay meaningful if its piece fell.
fn moved<'j>(j: &'j mut Json, rules: &Ruleset, action: Action) -> &'j mut Json {
    j.object(|l| {
        l.key("from").str(&name(rules, action.piece()));
        l.key("to").str(&name(rules, destination(rules, action)));
    })
}

/// A node's turn as the record writes it (spec 5.6): its number, the action, each side's picks, then
/// its marks (5.4).
fn line(rules: &Ruleset, tree: &Tree, node: &Node) -> Option<String> {
    let (turn, report) = node.turn?;
    let number = tree.node(node.parent?)?.state.turn();
    let mut text = format!("{number}. {}", rules.show(&turn.action));
    for (side, picks) in Side::BOTH.into_iter().zip(turn.picks) {
        if !picks.picks().is_empty() {
            let _ = write!(text, " [{}]", rules.show(&(side, picks)));
        }
    }
    let marks = Marks::of(&report);
    if !marks.is_empty() {
        let _ = write!(text, " {}", rules.show(&marks));
    }
    Some(text)
}

/// The side of each hoplite that fell in a node's turn, in the order its marks name them: whose it was
/// on the board the turn's combat struck.
fn fell(rules: &Ruleset, tree: &Tree, node: &Node) -> Vec<Side> {
    let Some((turn, report)) = node.turn else { return Vec::new() };
    let parent = node.parent.and_then(|at| tree.node(at));
    let Some(struck) = parent.and_then(|p| rules.apply_action(&p.state, turn.action).ok()) else {
        return Vec::new();
    };
    report
        .removed()
        .iter()
        .filter_map(|&tile| struck.piece_at(tile).map(|(side, _)| side))
        .collect()
}

/// The view a viewer receives after every change, with the move tree and the game's line through it.
pub(crate) fn view(
    rules: &Ruleset,
    v: &View,
    viewer: Viewer,
    tree: &Tree,
    main: &[usize],
) -> String {
    let p = rules.params();
    let s = &v.state;
    let mut j = Json::new();
    j.object(|o| {
        o.key("you").str(match viewer {
            Viewer::Both => "both",
            Viewer::Side(side) => letter(side),
        });
        o.key("radius").int(p.radius.into());
        o.key("roundLimit").int(p.round_limit.into());
        o.key("pointsToWin").int(p.points_to_win.into());
        o.key("turn").int(s.turn().into());
        o.key("toAct").str(letter(s.to_act()));
        o.key("points").array(|a| {
            for side in Side::BOTH {
                a.int(s.points(side).into());
            }
        });
        board(o, rules, s, &v.ids);
        o.key("stage");
        stage(o, rules, v);
        o.key("last");
        match v.last {
            Some((_, action)) => moved(o, rules, action),
            None => o.null(),
        };
        o.key("moves").array(|a| {
            for line in &v.moves {
                a.str(line);
            }
        });
        o.key("tree").object(|t| {
            t.key("nodes").array(|a| {
                for node in tree.nodes() {
                    a.object(|n| {
                        n.key("parent");
                        match node.parent {
                            Some(parent) => n.int(number(parent)),
                            None => n.null(),
                        };
                        n.key("line");
                        match line(rules, tree, node) {
                            Some(text) => n.str(&text),
                            None => n.null(),
                        };
                        n.key("fell").array(|f| {
                            for side in fell(rules, tree, node) {
                                f.str(letter(side));
                            }
                        });
                    });
                }
            });
            t.key("main").array(|a| {
                for &at in main {
                    a.int(number(at));
                }
            });
        });
        o.key("undoable").bool(v.undoable);
    });
    j.finish()
}

/// A position of the move tree: its board, whose turn it is, the score, the move that led there, and how
/// the game ended there, if it did.
pub(crate) fn position(rules: &Ruleset, node: &Node) -> String {
    let s = &node.state;
    let mut j = Json::new();
    j.object(|o| {
        o.key("turn").int(s.turn().into());
        o.key("toAct").str(letter(s.to_act()));
        o.key("points").array(|a| {
            for side in Side::BOTH {
                a.int(s.points(side).into());
            }
        });
        board(o, rules, s, &node.ids);
        o.key("last");
        match node.turn {
            Some((turn, _)) => moved(o, rules, turn.action),
            None => o.null(),
        };
        o.key("over");
        match s.phase() {
            Phase::Over(outcome) => o.object(|e| {
                e.key("result").str(result(outcome));
                e.key("reason").str(outcome.reason.code());
            }),
            _ => o.null(),
        };
    });
    j.finish()
}

/// The legal actions of the side to move: each action's notation, its piece, where it ends and its facing.
pub(crate) fn legal_actions(
    rules: &Ruleset,
    ids: &Ids,
    actions: impl Iterator<Item = Action>,
) -> String {
    let mut j = Json::new();
    j.array(|a| {
        for action in actions {
            a.object(|o| {
                o.key("n").str(&rules.show(&action).to_string());
                o.key("piece").int(id(ids, action.piece()));
                o.key("to").str(&name(rules, destination(rules, action)));
                o.key("facing").int(action.facing().index().into());
            });
        }
    });
    j.finish()
}

/// What an action would lead to: the board after it, its strikes, the choices still open, and each
/// defender's damage range.
pub(crate) fn preview(rules: &Ruleset, board: &State, ids: &Ids, preview: &Preview) -> String {
    let mut j = Json::new();
    preview_object(&mut j, rules, board, ids, preview);
    j.finish()
}

/// The event for an action just played: the board after it, before any damage, named with the
/// identifiers from just after the action.
pub(crate) fn played(
    rules: &Ruleset,
    side: Side,
    action: Action,
    board: &State,
    ids: &Ids,
) -> String {
    let mut j = Json::new();
    j.object(|o| {
        o.key("type").str("played");
        o.key("side").str(letter(side));
        o.key("action").str(&rules.show(&action).to_string());
        o.key("piece").int(id(ids, destination(rules, action)));
        o.key("board").object(|b| self::board(b, rules, board, ids));
    });
    j.finish()
}

/// The event for a combat revealed: every strike, every hit and the fallen, named as they stood, then
/// the board after the damage.
pub(crate) fn reveal(
    rules: &Ruleset,
    report: &CombatReport,
    struck: &Ids,
    after: &State,
    ids: &Ids,
) -> String {
    let mut j = Json::new();
    j.object(|o| {
        o.key("type").str("reveal");
        o.key("strikes").array(|a| {
            for &s in report.strikes() {
                strike(a, struck, s);
            }
        });
        o.key("hits").array(|a| {
            for h in report.hits() {
                a.object(|x| {
                    x.key("defender").int(id(struck, h.defender));
                    x.key("damage").int(h.damage.into());
                });
            }
        });
        o.key("removed").array(|a| {
            for &tile in report.removed() {
                a.int(id(struck, tile));
            }
        });
        o.key("scored");
        match report.scored() {
            Some(side) => o.str(letter(side)),
            None => o.null(),
        };
        o.key("board").object(|b| board(b, rules, after, ids));
    });
    j.finish()
}

/// The event for the end of the game.
pub(crate) fn game_over(outcome: Outcome) -> String {
    let mut j = Json::new();
    j.object(|o| {
        o.key("type").str("gameOver");
        o.key("result").str(result(outcome));
        o.key("reason").str(outcome.reason.code());
    });
    j.finish()
}

/// Writes a board's pieces with their bonuses, its wall links and its supports, as fields of the
/// current object. A piece's breadth is front armor in points, and its attack, from depth and the
/// centre, is in half-points.
fn board(j: &mut Json, rules: &Ruleset, state: &State, ids: &Ids) {
    j.key("pieces").array(|a| {
        for side in Side::BOTH {
            for p in state.pieces(side) {
                let bonus = rules.bonus(state, p.tile).unwrap_or_default();
                a.object(|o| {
                    o.key("id").int(id(ids, p.tile));
                    o.key("side").str(letter(side));
                    o.key("tile").str(&name(rules, p.tile));
                    o.key("facing").int(p.facing.index().into());
                    o.key("health").int(p.health.into());
                    o.key("breadth").int(bonus.breadth.into());
                    o.key("attack").int(bonus.attack.into());
                });
            }
        }
    });
    j.key("walls").array(|a| {
        for link in rules.walls(state) {
            a.array(|pair| {
                pair.int(id(ids, link.left));
                pair.int(id(ids, link.right));
            });
        }
    });
    j.key("supports").array(|a| {
        for u in rules.supports(state) {
            a.array(|pair| {
                pair.int(id(ids, u.supporter));
                pair.int(id(ids, u.supported));
            });
        }
    });
}

/// Writes the stage as a viewer may see it.
fn stage(j: &mut Json, rules: &Ruleset, v: &View) {
    j.object(|o| match &v.stage {
        Seen::Move(side) => {
            o.key("kind").str("move");
            o.key("side").str(letter(*side));
        }
        Seen::Presenting(_) => {
            o.key("kind").str("presenting");
        }
        Seen::Assign { owes, locked, commits } => {
            o.key("kind").str("assign");
            o.key("owes").array(|a| {
                for &owe in owes {
                    a.bool(owe);
                }
            });
            o.key("locked").array(|a| {
                for &lock in locked {
                    a.bool(lock);
                }
            });
            o.key("commits").array(|a| {
                for commit in commits {
                    match commit {
                        Some(picks) => a.array(|pairs| {
                            for pick in picks.picks() {
                                pairs.array(|pair| {
                                    pair.int(id(&v.ids, pick.striker));
                                    pair.int(id(&v.ids, pick.target));
                                });
                            }
                        }),
                        None => a.null(),
                    };
                }
            });
            // The session always has the combat while picks are owed; null only completes the type.
            o.key("combat");
            match &v.combat {
                Some(combat) => preview_object(o, rules, &v.state, &v.ids, combat),
                None => o.null(),
            };
        }
        Seen::Over(outcome) => {
            o.key("kind").str("over");
            o.key("result").str(result(*outcome));
            o.key("reason").str(outcome.reason.code());
        }
    });
}

/// Writes a preview as an object: the board after the action, then its combat.
fn preview_object<'j>(
    j: &'j mut Json,
    rules: &Ruleset,
    board: &State,
    ids: &Ids,
    preview: &Preview,
) -> &'j mut Json {
    j.object(|o| {
        self::board(o, rules, board, ids);
        o.key("strikes").array(|a| {
            for &s in preview.certain() {
                strike(a, ids, s);
            }
        });
        o.key("options").array(|a| {
            for p in preview.possible() {
                a.object(|option| {
                    option.key("striker").int(id(ids, p.left.attacker));
                    option.key("targets").array(|t| {
                        strike(t, ids, p.left);
                        strike(t, ids, p.right);
                    });
                });
            }
        });
        o.key("ranges").array(|a| {
            for r in preview.ranges() {
                a.object(|x| {
                    x.key("defender").int(id(ids, r.defender));
                    x.key("min").int(r.min.into());
                    x.key("max").int(r.max.into());
                });
            }
        });
    })
}

/// Writes a strike, naming its pieces by identifier; its attack is in half-points.
fn strike(j: &mut Json, ids: &Ids, s: Strike) {
    j.object(|o| {
        o.key("attacker").int(id(ids, s.attacker));
        o.key("defender").int(id(ids, s.defender));
        o.key("group").str(match s.group {
            Group::Front => "front",
            Group::Side => "side",
            Group::Rear => "rear",
        });
        o.key("attack").int(s.attack.into());
    });
}

#[cfg(test)]
mod tests {
    use phalanx_core::State;
    use phalanx_session::{Config, Session};

    use super::*;

    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    fn session(position: Option<&str>) -> Session {
        let labels = phalanx_core::Labels {
            date: "2026-09-26".into(),
            athens: "Human".into(),
            sparta: "Human".into(),
            clock: "off".into(),
        };
        let config = Config {
            rules: Ruleset::default(),
            labels,
            position: position.map(String::from),
            undo: true,
        };
        Session::new(config).unwrap()
    }

    #[test]
    fn the_start_view_names_every_piece_and_wall() {
        let s = session(None);
        // Each row with its bonuses: the back rows walled, the front rows walled and supported.
        let back = [1, 2, 2, 2, 1].map(|b| (b, 0));
        let front = [(1, 1), (2, 2), (2, 2), (2, 2), (2, 2), (1, 1)];
        let athens = ["a1", "b1", "c1", "d1", "e1"]
            .into_iter()
            .zip(back)
            .chain(["a2", "b2", "c2", "d2", "e2", "f2"].into_iter().zip(front));
        let sparta = ["d8", "e8", "f8", "g8", "h8", "i8"]
            .into_iter()
            .zip(front)
            .chain(["e9", "f9", "g9", "h9", "i9"].into_iter().zip(back));
        let pieces: Vec<String> = athens
            .map(|(tile, bonus)| ("A", tile, 0, bonus))
            .chain(sparta.map(|(tile, bonus)| ("S", tile, 3, bonus)))
            .zip(0..)
            .map(|((side, tile, facing, (breadth, attack)), id)| {
                format!(
                    r#"{{"id":{id},"side":"{side}","tile":"{tile}","facing":{facing},"health":4,"breadth":{breadth},"attack":{attack}}}"#
                )
            })
            .collect();
        let expected = format!(
            concat!(
                r#"{{"you":"both","radius":4,"roundLimit":60,"pointsToWin":5,"turn":1,"toAct":"A","points":[0,0],"#,
                r#""pieces":[{}],"walls":[[0,1],[1,2],[2,3],[3,4],[5,6],[6,7],[7,8],[8,9],[9,10],"#,
                r#"[12,11],[13,12],[14,13],[15,14],[16,15],[18,17],[19,18],[20,19],[21,20]],"#,
                r#""supports":[[0,5],[1,6],[0,6],[2,7],[1,7],[3,8],[2,8],[4,9],[3,9],[4,10],"#,
                r#"[17,11],[17,12],[18,12],[18,13],[19,13],[19,14],[20,14],[20,15],[21,15],[21,16]],"#,
                r#""stage":{{"kind":"move","side":"A"}},"last":null,"moves":[],"#,
                r#""tree":{{"nodes":[{{"parent":null,"line":null,"fell":[]}}],"main":[0]}},"undoable":false}}"#
            ),
            pieces.join(",")
        );
        assert_eq!(
            view(s.rules(), &s.view(Viewer::Both), Viewer::Both, s.tree(), s.main_line()),
            expected
        );
    }

    #[test]
    fn legal_actions_name_their_piece_destination_and_facing() {
        let s = session(None);
        let v = s.view(Viewer::Both);
        let text = legal_actions(s.rules(), &v.ids, s.legal_actions().unwrap());
        assert!(text.starts_with(r#"[{"n":"a1:NE","piece":0,"to":"a1","facing":1},"#), "{text}");
        assert_eq!(text.matches(r#"{"n":"#).count(), 221);
        // The last is a two-tile step, which names the tile two away.
        assert!(text.ends_with(r#"{"n":"f2-h4:NW","piece":10,"to":"h4","facing":5}]"#), "{text}");
    }

    #[test]
    fn a_side_sees_the_other_sides_lock_but_not_its_picks() {
        let mut s = session(Some(Q39));
        let rules = s.rules().clone();
        s.submit_action(rules.parse("g5-g6:NW").unwrap()).unwrap();
        s.presentation_done().unwrap();
        let (side, picks) = rules.parse::<(Side, phalanx_core::Assignment)>("A: g6>f6").unwrap();
        s.submit_assignment(side, picks).unwrap();
        let seen = |viewer| view(&rules, &s.view(viewer), viewer, s.tree(), s.main_line());
        let sparta = seen(Viewer::Side(Side::Sparta));
        assert!(sparta.starts_with(r#"{"you":"S","#), "{sparta}");
        assert!(sparta.contains(concat!(
            r#""stage":{"kind":"assign","owes":[true,true],"locked":[true,false],"#,
            r#""commits":[null,null],"combat":{"pieces":["#
        )));
        let athens = seen(Viewer::Side(Side::Athens));
        assert!(athens.starts_with(r#"{"you":"A","#), "{athens}");
        assert!(athens.contains(r#""locked":[true,false],"commits":[[[5,9]],null]"#), "{athens}");
    }

    #[test]
    fn the_worked_example_preview_carries_the_spec_badges() {
        let s = session(Some(Q39));
        let rules = s.rules();
        let action: Action = rules.parse("g5-g6:NW").unwrap();
        let before: State = rules.parse(Q39).unwrap();
        let board = rules.apply_action(&before, action).unwrap();
        let ids = s.view(Viewer::Both).ids.after(action, rules.board());
        let text = preview(rules, &board, &ids, &s.preview(action).unwrap());
        // Ids: d4 3, e4 4, g6 5 (g5 stepped there), e5 6, f6 9, g7 10.
        assert!(
            text.ends_with(concat!(
                r#""ranges":[{"defender":3,"min":0,"max":0},{"defender":4,"min":0,"max":1},"#,
                r#"{"defender":6,"min":1,"max":1},{"defender":9,"min":0,"max":1},"#,
                r#"{"defender":5,"min":0,"max":0},{"defender":10,"min":0,"max":0}]}"#
            )),
            "{text}"
        );
        assert!(text.contains(r#"{"striker":5,"targets":[{"attacker":5,"defender":9,"group":"side","attack":2},{"attacker":5,"defender":10,"group":"front","attack":2}]}"#), "{text}");
    }
}
