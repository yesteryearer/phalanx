//! The game in progress: its record, and the stage that says who may act (design-m2-m3 section 1.1).

use phalanx_core::{Labels, LegalActions, Record, Ruleset, Side, State};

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
        }
    }

    /// The game record so far (spec 5.6).
    pub fn record(&self) -> String {
        self.record.to_string()
    }
}
