//! The authority (spec 6.5; design-m2-m3 section 3.3): one game behind the message API. Requests arrive
//! as notation and numbers; each returns its reply and the events it caused, as JSON, in the order the
//! interface applies them: played, reveal, view, then gameOver.

use phalanx_core::{Action, Assignment, Labels, Pick, RecordErrorKind, Ruleset, Side};
use phalanx_session::{Config, ConfigError, Ids, Node, Session, SessionError, Update, Viewer};

use crate::json::Json;
use crate::protocol;

/// Local test games show both sides; the computer mode (milestone 3) shows only the human's.
const VIEWER: Viewer = Viewer::Both;

/// The authority: the game in progress, once one has started.
#[derive(Debug, Default)]
pub struct Authority {
    game: Option<Session>,
}

/// What a request produced: its reply, then the events it caused, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Out {
    /// The reply's value as JSON, or why the request was refused.
    pub reply: Result<String, Refusal>,
    /// Each event, as JSON.
    pub events: Vec<String>,
}

/// Why a request was refused: the protocol's code, and a message for developers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The error code (design-m2-m3 section 3.2).
    pub code: &'static str,
    /// What went wrong, in words.
    pub message: String,
}

impl Out {
    /// The reply and the events as one JSON text: `{"ok":…,"events":[…]}`, or
    /// `{"err":{"code":…,"message":…},"events":[…]}`.
    pub fn json(&self) -> String {
        let mut j = Json::new();
        j.object(|o| {
            match &self.reply {
                Ok(value) => o.key("ok").raw(value),
                Err(refusal) => o.key("err").object(|e| {
                    e.key("code").str(refusal.code);
                    e.key("message").str(&refusal.message);
                }),
            };
            o.key("events").array(|a| {
                for event in &self.events {
                    a.raw(event);
                }
            });
        });
        j.finish()
    }
}

impl Authority {
    /// Starts a local test game on `date`, from `position` in PPN or from the ruleset's start. A game
    /// that cannot start leaves the current one as it was.
    pub fn new_game(&mut self, date: String, position: Option<String>) -> Out {
        let labels =
            Labels { date, athens: "Human".into(), sparta: "Human".into(), clock: "off".into() };
        let config = Config { rules: Ruleset::default(), labels, position, undo: true };
        match Session::new(config) {
            Ok(session) => done(vec![view(self.game.insert(session))]),
            Err(e) => refused(config_refusal(e)),
        }
    }

    /// The legal actions of the side to move in the game, or at the position `node` of the move tree.
    pub fn legal_actions(&self, node: Option<u32>) -> Out {
        self.read(|game| {
            let rules = game.rules();
            match node {
                None => {
                    let actions = game.legal_actions().map_err(refusal)?;
                    Ok(protocol::legal_actions(rules, game.ids(), actions))
                }
                Some(at) => {
                    let (at, node) = node_at(game, at)?;
                    let actions = game.node_actions(at).map_err(refusal)?;
                    Ok(protocol::legal_actions(rules, &node.ids, actions))
                }
            }
        })
    }

    /// What `action`, in notation, would lead to in the game, or from the position `node` of the move
    /// tree.
    pub fn preview(&self, action: &str, node: Option<u32>) -> Out {
        self.read(|game| {
            let action = parse(game, action)?;
            let (state, ids, preview) = match node {
                None => (*game.state(), game.ids(), game.preview(action).map_err(refusal)?),
                Some(at) => {
                    let (at, node) = node_at(game, at)?;
                    (node.state, &node.ids, game.node_preview(at, action).map_err(refusal)?)
                }
            };
            let rules = game.rules();
            // The session has just accepted the action, so the core applies it too.
            let board =
                rules.apply_action(&state, action).map_err(|e| refusal(SessionError::Action(e)))?;
            Ok(protocol::preview(rules, &board, &ids.after(action, rules.board()), &preview))
        })
    }

    /// The position `node` of the move tree (spec 9.3).
    pub fn position(&self, node: u32) -> Out {
        self.read(|game| Ok(protocol::position(game.rules(), node_at(game, node)?.1)))
    }

    /// Plays `action`, in notation, and each side's picks from the position `node` of the move tree, as
    /// a variation: the game itself is untouched. The reply is the number of the position reached.
    pub fn explore(&mut self, node: u32, action: &str, athens: &[u32], sparta: &[u32]) -> Out {
        let reached = self.game.as_mut().ok_or_else(no_game).and_then(|game| {
            let action = parse(game, action)?;
            let (at, node) = node_at(game, node)?;
            // The picks name the pieces as they stand after the action, as its preview does.
            let ids = node.ids.after(action, game.rules().board());
            let picks = [assignment(&ids, athens)?, assignment(&ids, sparta)?];
            let reached = game.explore(at, action, picks).map_err(refusal)?;
            Ok((reached, vec![view(game)]))
        });
        match reached {
            Ok((node, events)) => Out { reply: Ok(node.to_string()), events },
            Err(refusal) => refused(refusal),
        }
    }

    /// Plays `action`, in notation, for the side to move.
    pub fn submit_action(&mut self, action: &str) -> Out {
        self.change(|game| {
            let action = parse(game, action)?;
            // The pieces as they stand after the action, before any damage, name the combat's strikes.
            let struck = game.ids().after(action, game.rules().board());
            let update = game.submit_action(action).map_err(refusal)?;
            Ok(events(game, &update, &struck))
        })
    }

    /// Locks in `side`'s picks (`A` or `S`): `pairs` holds each striker's identifier followed by its
    /// target's.
    pub fn submit_assignment(&mut self, side: &str, pairs: &[u32]) -> Out {
        self.change(|game| {
            let side = match side {
                "A" => Side::Athens,
                "S" => Side::Sparta,
                _ => return Err(refuse("bad-request", format!("{side:?} is not a side"))),
            };
            let picks = assignment(game.ids(), pairs)?;
            let struck = game.ids().clone();
            let update = game.submit_assignment(side, picks).map_err(refusal)?;
            Ok(events(game, &update, &struck))
        })
    }

    /// Says the interface has finished showing what happened.
    pub fn presentation_done(&mut self) -> Out {
        self.change(|game| {
            let update = game.presentation_done().map_err(refusal)?;
            Ok(events(game, &update, game.ids()))
        })
    }

    /// Takes back the last action.
    pub fn undo(&mut self) -> Out {
        self.change(|game| {
            let update = game.undo().map_err(refusal)?;
            Ok(events(game, &update, game.ids()))
        })
    }

    /// The game record (spec 5.6).
    pub fn export_record(&self) -> Out {
        self.read(|game| {
            let mut j = Json::new();
            j.str(&game.record());
            Ok(j.finish())
        })
    }

    /// Answers a request that only reads the game.
    fn read(&self, answer: impl FnOnce(&Session) -> Result<String, Refusal>) -> Out {
        match self.game.as_ref().ok_or_else(no_game).and_then(answer) {
            Ok(value) => Out { reply: Ok(value), events: Vec::new() },
            Err(refusal) => refused(refusal),
        }
    }

    /// Carries out a request that changes the game: the reply is null, and the events follow.
    fn change(&mut self, act: impl FnOnce(&mut Session) -> Result<Vec<String>, Refusal>) -> Out {
        match self.game.as_mut().ok_or_else(no_game).and_then(act) {
            Ok(events) => done(events),
            Err(refusal) => refused(refusal),
        }
    }
}

/// The events of a change, in order. `struck` names the pieces as they stood when the action was
/// played and its combat struck.
fn events(game: &Session, update: &Update, struck: &Ids) -> Vec<String> {
    let rules = game.rules();
    let mut events = Vec::new();
    if let Some(p) = &update.played {
        events.push(protocol::played(rules, p.side, p.action, &p.board, struck));
    }
    if let Some(report) = &update.revealed {
        events.push(protocol::reveal(rules, report, struck, game.state(), game.ids()));
    }
    events.push(view(game));
    if let Some(outcome) = update.over {
        events.push(protocol::game_over(outcome));
    }
    events
}

/// The view event.
fn view(game: &Session) -> String {
    let mut j = Json::new();
    j.object(|o| {
        o.key("type").str("view");
        let seen = game.view(VIEWER);
        o.key("view").raw(&protocol::view(
            game.rules(),
            &seen,
            VIEWER,
            game.tree(),
            game.main_line(),
        ));
    });
    j.finish()
}

/// The position numbered `at` in the move tree.
fn node_at(game: &Session, at: u32) -> Result<(usize, &Node), Refusal> {
    let at = usize::try_from(at).map_err(|_| refusal(SessionError::NoNode))?;
    game.tree().node(at).map(|node| (at, node)).ok_or_else(|| refusal(SessionError::NoNode))
}

/// An action in the game's notation.
fn parse(game: &Session, text: &str) -> Result<Action, Refusal> {
    game.rules()
        .parse(text)
        .map_err(|_| refuse("bad-notation", format!("{text:?} is not an action")))
}

/// One side's picks from identifier pairs: each striker's, then its target's.
fn assignment(ids: &Ids, pairs: &[u32]) -> Result<Assignment, Refusal> {
    let (pairs, []) = pairs.as_chunks::<2>() else {
        return Err(refuse("bad-request", "the identifiers do not come in pairs".into()));
    };
    let tile = |id: u32| {
        u8::try_from(id)
            .ok()
            .and_then(|id| ids.tile_of(id))
            .ok_or_else(|| refuse("bad-assignment", format!("no piece has the identifier {id}")))
    };
    let mut picks = Assignment::new();
    for &[striker, target] in pairs {
        let pick = Pick { striker: tile(striker)?, target: tile(target)? };
        if picks.target_of(pick.striker).is_some() {
            return Err(refuse("bad-assignment", format!("striker {striker} is picked twice")));
        }
        // An assignment holds at most sixteen picks, fewer than the pieces a full board can hold.
        if !picks.insert(pick) {
            return Err(refuse("bad-assignment", "there are too many picks".into()));
        }
    }
    Ok(picks)
}

/// A request's success: a null reply and its events.
fn done(events: Vec<String>) -> Out {
    Out { reply: Ok("null".into()), events }
}

/// A request's refusal, with no events.
fn refused(refusal: Refusal) -> Out {
    Out { reply: Err(refusal), events: Vec::new() }
}

fn refuse(code: &'static str, message: String) -> Refusal {
    Refusal { code, message }
}

fn no_game() -> Refusal {
    refuse("no-game", "no game has started".into())
}

/// The protocol's code and message for a game that cannot start.
fn config_refusal(e: ConfigError) -> Refusal {
    let message = match e {
        ConfigError::Position(e) => {
            format!("the start position is not valid notation (byte {})", e.at)
        }
        ConfigError::Record(RecordErrorKind::Value(tag)) => {
            format!("the {tag} label has a character a record cannot hold")
        }
        ConfigError::Record(_) => "the start position does not await an action".into(),
    };
    refuse("bad-config", message)
}

/// The protocol's code and message for a request the session refuses.
fn refusal(e: SessionError) -> Refusal {
    let (code, message) = match e {
        SessionError::WrongStage => {
            ("wrong-stage", "the game is not at a stage that accepts this request".into())
        }
        SessionError::Action(_) => ("illegal-action", "the action is not legal".into()),
        SessionError::NothingToAssign(side) => {
            ("nothing-to-assign", format!("{side:?} has no choice to make"))
        }
        SessionError::AlreadyLocked(side) => {
            ("already-locked", format!("{side:?} has already locked in"))
        }
        SessionError::Assignment(_) => ("bad-assignment", "the picks do not fit the combat".into()),
        SessionError::GameOver => ("game-over", "the game is over".into()),
        SessionError::UndoDisabled => {
            ("undo-unavailable", "moves cannot be taken back in this game".into())
        }
        SessionError::NothingToUndo => {
            ("nothing-to-undo", "there is no action to take back".into())
        }
        SessionError::NoNode => ("no-node", "no position of the move tree has that number".into()),
        SessionError::LiveGame => {
            ("live-game", "a game against the computer can branch only once it is over".into())
        }
    };
    refuse(code, message)
}

#[cfg(test)]
mod tests {
    use phalanx_core::{ActionError, AssignmentError};

    use super::*;

    #[test]
    fn every_session_refusal_has_its_code() {
        let cases = [
            (
                SessionError::WrongStage,
                "wrong-stage",
                "the game is not at a stage that accepts this request",
            ),
            (
                SessionError::Action(ActionError::NoPiece),
                "illegal-action",
                "the action is not legal",
            ),
            (
                SessionError::NothingToAssign(Side::Sparta),
                "nothing-to-assign",
                "Sparta has no choice to make",
            ),
            (
                SessionError::AlreadyLocked(Side::Sparta),
                "already-locked",
                "Sparta has already locked in",
            ),
            (
                SessionError::Assignment(AssignmentError::WrongPhase),
                "bad-assignment",
                "the picks do not fit the combat",
            ),
            (SessionError::GameOver, "game-over", "the game is over"),
            (
                SessionError::UndoDisabled,
                "undo-unavailable",
                "moves cannot be taken back in this game",
            ),
            (SessionError::NothingToUndo, "nothing-to-undo", "there is no action to take back"),
            (SessionError::NoNode, "no-node", "no position of the move tree has that number"),
            (
                SessionError::LiveGame,
                "live-game",
                "a game against the computer can branch only once it is over",
            ),
        ];
        for (e, code, message) in cases {
            assert_eq!(refusal(e), refuse(code, message.into()), "{e:?}");
        }
    }
}
