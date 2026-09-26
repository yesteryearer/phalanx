//! The game in progress: its record, and the stage that says who may act (design-m2-m3 section 1.1).

use phalanx_core::{
    Action, Assignment, CombatReport, Labels, LegalActions, Record, RecordErrorKind, Ruleset, Side,
    State,
};

use crate::error::{ConfigError, SessionError};

/// How a game is set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The rules.
    pub rules: Ruleset,
    /// The date, the players and the clock setting, for the record.
    pub labels: Labels,
    /// A position to start from instead of the ruleset's start, in PPN.
    pub position: Option<String>,
    /// Whether moves may be taken back, as in local test games.
    pub undo: bool,
}

/// Where a game stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The side owes an action.
    Move(Side),
    /// The interface is showing what just happened. Nothing else is accepted until it is done, so no
    /// animation runs inside a decision window.
    Presenting(Next),
}

/// What comes after the interface has shown what happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// The sides choose their targets.
    Assign,
    /// The next side moves.
    Move,
}

/// An action just played, and the board it left, before any damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Played {
    /// Who played it.
    pub side: Side,
    /// The action.
    pub action: Action,
    /// The board after the action, with its combat pending.
    pub board: State,
}

/// What a request changed, for the interface to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Update {
    /// The action just played.
    pub played: Option<Played>,
    /// What the combat did, revealed to both sides together.
    pub revealed: Option<CombatReport>,
    /// The sides whose decision window just opened: Athens, then Sparta.
    pub windows: Option<[bool; 2]>,
}

/// A game in progress.
#[derive(Clone, Debug)]
pub struct Session {
    record: Record,
    stage: Stage,
}

impl Session {
    /// Starts a game.
    ///
    /// # Errors
    /// A start position that is not valid notation, or labels or a start position the record refuses.
    pub fn new(config: Config) -> Result<Session, ConfigError> {
        let position = match &config.position {
            Some(text) => Some(config.rules.parse::<State>(text).map_err(ConfigError::Position)?),
            None => None,
        };
        let record =
            Record::new(config.rules, config.labels, position).map_err(ConfigError::Record)?;
        let stage = Stage::Move(record.state().to_act());
        Ok(Session { record, stage })
    }

    /// Where the game stands.
    pub const fn stage(&self) -> &Stage {
        &self.stage
    }

    /// The position: with its combat pending while picks are owed.
    pub const fn state(&self) -> &State {
        self.record.state()
    }

    /// The legal actions of the side to move, in increasing index.
    ///
    /// # Errors
    /// `WrongStage` unless an action is owed.
    pub fn legal_actions(&self) -> Result<LegalActions<'_>, SessionError> {
        match self.stage {
            Stage::Move(_) => Ok(self.record.rules().legal_actions(self.record.state())),
            Stage::Presenting(_) => Err(SessionError::WrongStage),
        }
    }

    /// Plays the side to move's action.
    ///
    /// # Errors
    /// `WrongStage` unless an action is owed, and `Action` with the core's reason for an illegal one.
    pub fn submit_action(&mut self, action: Action) -> Result<Update, SessionError> {
        let Stage::Move(side) = self.stage else { return Err(SessionError::WrongStage) };
        let rules = self.record.rules();
        let board =
            rules.apply_action(self.record.state(), action).map_err(SessionError::Action)?;
        // With nobody owing a choice the combat resolves at once; otherwise it waits for the picks.
        let revealed = self.record.push(action, [Assignment::new(); 2]).map_err(refused)?;
        let next = if revealed.is_some() { Next::Move } else { Next::Assign };
        self.stage = Stage::Presenting(next);
        Ok(Update { played: Some(Played { side, action, board }), revealed, ..Update::default() })
    }

    /// Says the interface has finished showing what happened, which opens the next decision windows.
    ///
    /// # Errors
    /// `WrongStage` unless the interface was showing something.
    pub fn presentation_done(&mut self) -> Result<Update, SessionError> {
        let Stage::Presenting(next) = self.stage else { return Err(SessionError::WrongStage) };
        let side = self.record.state().to_act();
        match next {
            Next::Move => self.stage = Stage::Move(side),
            Next::Assign => return Err(SessionError::WrongStage),
        }
        Ok(Update { windows: Some(Side::BOTH.map(|s| s == side)), ..Update::default() })
    }

    /// The game record so far (spec 5.6).
    pub fn record(&self) -> String {
        self.record.to_string()
    }
}

/// The session's reason for a refusal the record reports.
fn refused(kind: RecordErrorKind) -> SessionError {
    match kind {
        RecordErrorKind::Action(e) => SessionError::Action(e),
        _ => SessionError::WrongStage,
    }
}
