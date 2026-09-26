//! Why a game could not start, and why a request was refused.

use phalanx_core::{ActionError, AssignmentError, ParseError, RecordErrorKind, Side};

/// Why a game could not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// The start position is not valid notation.
    Position(ParseError),
    /// The labels or the start position do not make a valid record.
    Record(RecordErrorKind),
}

/// Why a request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionError {
    /// The game is not at a stage that accepts this request.
    WrongStage,
    /// The action is not legal.
    Action(ActionError),
    /// The side has no choice to make in this combat.
    NothingToAssign(Side),
    /// The side has already locked in its picks.
    AlreadyLocked(Side),
    /// The picks do not fit the combat.
    Assignment(AssignmentError),
    /// The game is over.
    GameOver,
    /// Moves cannot be taken back in this game.
    UndoDisabled,
    /// There is no action to take back.
    NothingToUndo,
    /// No position of the move tree has that number.
    NoNode,
    /// A game against the computer cannot branch until it is over.
    LiveGame,
}
