//! The authority (spec 6.5; design-m2-m3 section 3.3): one game behind the message API. Requests arrive
//! as notation and numbers; each returns its reply and the events it caused, as JSON, in the order the
//! interface applies them: played, reveal, view, then gameOver. Against the computer, Diogenes plays one
//! side: `next_wake` says when it owes a decision, and `wake` makes it.

use std::fmt;

use phalanx_ai::{Diogenes, Player};
use phalanx_core::{Action, Assignment, Labels, Pick, RecordErrorKind, Ruleset, Side};
use phalanx_search::Settings;
use phalanx_session::{
    Config, ConfigError, Ids, Node, Session, SessionError, Stage, Update, Viewer,
};

use crate::json::Json;
use crate::protocol;

/// The most simulations a move Diogenes may be given.
const MOST_SIMULATIONS: u32 = 1_000_000;

/// The largest seed a browser number holds exactly: 2^53 − 1.
const MOST_SEED: f64 = 9_007_199_254_740_991.0;

/// The computer's side in a game against it, and the player that decides for it.
struct Computer {
    side: Side,
    player: Diogenes,
}

impl fmt::Debug for Computer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Computer").field("side", &self.side).finish_non_exhaustive()
    }
}

/// What the computer owes when it is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Due {
    Move,
    Picks,
}

/// The authority: the game in progress once one has started, the computer if it plays a side, and who
/// the views are for: both sides in a local test game, the human's side against the computer.
#[derive(Debug)]
pub struct Authority {
    game: Option<Session>,
    computer: Option<Computer>,
    viewer: Viewer,
}

impl Default for Authority {
    /// An authority with no game yet.
    fn default() -> Authority {
        Authority { game: None, computer: None, viewer: Viewer::Both }
    }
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
        self.start(config, None, Viewer::Both)
    }

    /// Starts a game against Diogenes on `date`, from `position` in PPN or from the ruleset's start: the
    /// human plays `human` (`A` or `S`), and Diogenes v0.2 the other side, searching `simulations` a move
    /// from `seed` (a whole number from 0 to 2^53 − 1, as a browser number holds it). Moves cannot be
    /// taken back, and the views show only the human's side. A game that cannot start leaves the current
    /// one as it was.
    pub fn new_computer_game(
        &mut self,
        date: String,
        human: &str,
        seed: f64,
        simulations: u32,
        position: Option<String>,
    ) -> Out {
        let human = match side(human) {
            Ok(side) => side,
            Err(refusal) => return refused(refusal),
        };
        if !(seed.is_finite() && (0.0..=MOST_SEED).contains(&seed) && seed.fract() == 0.0) {
            let message = "the seed is not a whole number from 0 to 2^53 − 1".into();
            return refused(refuse("bad-config", message));
        }
        if !(1..=MOST_SIMULATIONS).contains(&simulations) {
            let message = "Diogenes' budget is not from 1 to 1,000,000 simulations".into();
            return refused(refuse("bad-config", message));
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the seed was just checked to be a whole number from 0 to 2^53 − 1"
        )]
        let seed = seed as u64;
        let name = format!("Computer: diogenes:v=0.2:sims={simulations}, seed {seed}");
        let (athens, sparta) = match human {
            Side::Athens => ("Human".into(), name),
            Side::Sparta => (name, "Human".into()),
        };
        let rules = Ruleset::default();
        let labels = Labels { date, athens, sparta, clock: "off".into() };
        let config = Config { rules: rules.clone(), labels, position, undo: false };
        let settings = Settings { simulations, ..Settings::default() };
        let computer =
            Computer { side: human.other(), player: Diogenes::v0_2(rules, seed, settings) };
        self.start(config, Some(computer), Viewer::Side(human))
    }

    /// When the computer is next due to decide (design-m2-m3 section 3.3): 0, at once, while it owes an
    /// action or picks it has not locked in; NaN while it owes nothing.
    pub fn next_wake(&self) -> f64 {
        if self.due().is_some() { 0.0 } else { f64::NAN }
    }

    /// Lets the computer make the decision it owes, if it owes one. Its events follow as the human's
    /// would; with nothing due there are none.
    pub fn wake(&mut self) -> Out {
        let Some(due) = self.due() else { return done(Vec::new()) };
        let viewer = self.viewer;
        let (Some(game), Some(computer)) = (self.game.as_mut(), self.computer.as_mut()) else {
            return done(Vec::new());
        };
        let decided = match due {
            Due::Move => match computer.player.choose_action(game.state()) {
                Some(action) => play(game, action, viewer),
                None => Err(refuse("wrong-stage", "the computer has no action to play".into())),
            },
            Due::Picks => {
                let picks = computer.player.choose_assignment(game.state(), computer.side);
                lock(game, computer.side, picks, viewer)
            }
        };
        match decided {
            Ok(events) => done(events),
            Err(refusal) => refused(refusal),
        }
    }

    /// Starts the game `config` describes, with the computer and the viewer it is played with.
    fn start(&mut self, config: Config, computer: Option<Computer>, viewer: Viewer) -> Out {
        match Session::new(config) {
            Ok(session) => {
                self.computer = computer;
                self.viewer = viewer;
                done(vec![view(self.game.insert(session), viewer)])
            }
            Err(e) => refused(config_refusal(e)),
        }
    }

    /// What the computer owes now: its action, or its picks.
    fn due(&self) -> Option<Due> {
        let (game, computer) = (self.game.as_ref()?, self.computer.as_ref()?);
        match game.stage() {
            Stage::Move(side) if *side == computer.side => Some(Due::Move),
            Stage::Assign { owes, commits } => {
                let at = index(computer.side);
                (owes[at] && commits[at].is_none()).then_some(Due::Picks)
            }
            _ => None,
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
        let viewer = self.viewer;
        let reached = self.game.as_mut().ok_or_else(no_game).and_then(|game| {
            let action = parse(game, action)?;
            let (at, node) = node_at(game, node)?;
            // The picks name the pieces as they stand after the action, as its preview does.
            let ids = node.ids.after(action, game.rules().board());
            let picks = [assignment(&ids, athens)?, assignment(&ids, sparta)?];
            let reached = game.explore(at, action, picks).map_err(refusal)?;
            Ok((reached, vec![view(game, viewer)]))
        });
        match reached {
            Ok((node, events)) => Out { reply: Ok(node.to_string()), events },
            Err(refusal) => refused(refusal),
        }
    }

    /// Plays `action`, in notation, for the side to move; against the computer, only for the human's.
    pub fn submit_action(&mut self, action: &str) -> Out {
        let (theirs, viewer) = (self.computer.as_ref().map(|c| c.side), self.viewer);
        self.change(|game| {
            if let (Stage::Move(side), Some(theirs)) = (game.stage(), theirs)
                && *side == theirs
            {
                return Err(not_yours(theirs));
            }
            let action = parse(game, action)?;
            play(game, action, viewer)
        })
    }

    /// Locks in `side`'s picks (`A` or `S`): `pairs` holds each striker's identifier followed by its
    /// target's. Against the computer, only the human's side locks in this way.
    pub fn submit_assignment(&mut self, side: &str, pairs: &[u32]) -> Out {
        let (theirs, viewer) = (self.computer.as_ref().map(|c| c.side), self.viewer);
        self.change(|game| {
            let side = self::side(side)?;
            if theirs == Some(side) {
                return Err(not_yours(side));
            }
            let picks = assignment(game.ids(), pairs)?;
            lock(game, side, picks, viewer)
        })
    }

    /// Says the interface has finished showing what happened.
    pub fn presentation_done(&mut self) -> Out {
        let viewer = self.viewer;
        self.change(|game| {
            let update = game.presentation_done().map_err(refusal)?;
            Ok(events(game, &update, game.ids(), viewer))
        })
    }

    /// Takes back the last action.
    pub fn undo(&mut self) -> Out {
        let viewer = self.viewer;
        self.change(|game| {
            let update = game.undo().map_err(refusal)?;
            Ok(events(game, &update, game.ids(), viewer))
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

/// Plays `action` for the side to move, and gives the events it caused.
fn play(game: &mut Session, action: Action, viewer: Viewer) -> Result<Vec<String>, Refusal> {
    // The pieces as they stand after the action, before any damage, name the combat's strikes.
    let struck = game.ids().after(action, game.rules().board());
    let update = game.submit_action(action).map_err(refusal)?;
    Ok(events(game, &update, &struck, viewer))
}

/// Locks in `side`'s picks, and gives the events it caused.
fn lock(
    game: &mut Session,
    side: Side,
    picks: Assignment,
    viewer: Viewer,
) -> Result<Vec<String>, Refusal> {
    let struck = game.ids().clone();
    let update = game.submit_assignment(side, picks).map_err(refusal)?;
    Ok(events(game, &update, &struck, viewer))
}

/// The events of a change, in order, for `viewer`. `struck` names the pieces as they stood when the
/// action was played and its combat struck.
fn events(game: &Session, update: &Update, struck: &Ids, viewer: Viewer) -> Vec<String> {
    let rules = game.rules();
    let mut events = Vec::new();
    if let Some(p) = &update.played {
        events.push(protocol::played(rules, p.side, p.action, &p.board, struck));
    }
    if let Some(report) = &update.revealed {
        events.push(protocol::reveal(rules, report, struck, game.state(), game.ids()));
    }
    events.push(view(game, viewer));
    if let Some(outcome) = update.over {
        events.push(protocol::game_over(outcome));
    }
    events
}

/// The view event, for `viewer`.
fn view(game: &Session, viewer: Viewer) -> String {
    let mut j = Json::new();
    j.object(|o| {
        o.key("type").str("view");
        let seen = game.view(viewer);
        o.key("view").raw(&protocol::view(
            game.rules(),
            &seen,
            viewer,
            game.tree(),
            game.main_line(),
        ));
    });
    j.finish()
}

/// A side from its letter.
fn side(letter: &str) -> Result<Side, Refusal> {
    match letter {
        "A" => Ok(Side::Athens),
        "S" => Ok(Side::Sparta),
        _ => Err(refuse("bad-request", format!("{letter:?} is not a side"))),
    }
}

/// Athens first, then Sparta, as the session orders the sides.
const fn index(side: Side) -> usize {
    match side {
        Side::Athens => 0,
        Side::Sparta => 1,
    }
}

/// The refusal of a decision the human tried to make for the computer's side.
fn not_yours(side: Side) -> Refusal {
    refuse("not-your-side", format!("{side:?} is the computer's side"))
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
