//! The game in progress: its record, and the stage that says who may act (design-m2-m3 section 1.1).

use phalanx_core::{
    Action, Assignment, CombatReport, Labels, LegalActions, Outcome, Preview, Record,
    RecordErrorKind, Ruleset, Side, State,
};

use crate::error::{ConfigError, SessionError};
use crate::ids::Ids;
use crate::tree::{Tree, TreeError};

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
    /// Each side that owes picks chooses them in secret; `commits` holds what each has locked in.
    Assign {
        /// Whether each side, Athens then Sparta, has a striker with two options.
        owes: [bool; 2],
        /// What each side has locked in so far.
        commits: [Option<Assignment>; 2],
    },
    /// The game is over.
    Over(Outcome),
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
    /// The side that just locked in its picks.
    pub locked: Option<Side>,
    /// What the combat did, revealed to both sides together.
    pub revealed: Option<CombatReport>,
    /// The sides whose decision window just opened: Athens, then Sparta.
    pub windows: Option<[bool; 2]>,
    /// How the game ended, if it just did.
    pub over: Option<Outcome>,
}

/// A game in progress.
#[derive(Clone, Debug)]
pub struct Session {
    pub(crate) record: Record,
    pub(crate) stage: Stage,
    pub(crate) undo: bool,
    pub(crate) ids: Ids,
    /// The position before the last action, for the preview of its combat.
    pub(crate) before: State,
    /// Every position reached, and every variation tried.
    pub(crate) tree: Tree,
    /// The tree's positions of the game as played, the start first.
    pub(crate) main: Vec<usize>,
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
        let start = *record.state();
        let stage = Stage::Move(start.to_act());
        Ok(Session {
            record,
            stage,
            undo: config.undo,
            ids: Ids::start(&start),
            before: start,
            tree: Tree::new(start),
            main: vec![0],
        })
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
            _ => Err(self.refusal()),
        }
    }

    /// Each piece's identifier.
    pub const fn ids(&self) -> &Ids {
        &self.ids
    }

    /// The rules.
    pub const fn rules(&self) -> &Ruleset {
        self.record.rules()
    }

    /// What an action by the side to move would lead to (spec 6.3), for the interface's preview.
    ///
    /// # Errors
    /// `WrongStage` unless an action is owed, and `Action` with the core's reason for an illegal one.
    pub fn preview(&self, action: Action) -> Result<Preview, SessionError> {
        match self.stage {
            Stage::Move(_) => self
                .record
                .rules()
                .preview(self.record.state(), action)
                .map_err(SessionError::Action),
            _ => Err(self.refusal()),
        }
    }

    /// Plays the side to move's action.
    ///
    /// # Errors
    /// `WrongStage` unless an action is owed, and `Action` with the core's reason for an illegal one.
    pub fn submit_action(&mut self, action: Action) -> Result<Update, SessionError> {
        let Stage::Move(side) = self.stage else { return Err(self.refusal()) };
        let rules = self.record.rules();
        let board =
            rules.apply_action(self.record.state(), action).map_err(SessionError::Action)?;
        // With nobody owing a choice the combat resolves at once; otherwise it waits for the picks.
        let before = *self.record.state();
        let revealed = self.record.push(action, [Assignment::new(); 2]).map_err(refused)?;
        self.before = before;
        self.ids.played(action, self.record.rules().board());
        if let Some(report) = revealed {
            self.ids.removed(report.removed());
            self.adopt(&report);
        }
        let over = if revealed.is_some() {
            self.after_combat()
        } else {
            self.stage = Stage::Presenting(Next::Assign);
            None
        };
        Ok(Update {
            played: Some(Played { side, action, board }),
            revealed,
            over,
            ..Update::default()
        })
    }

    /// Locks in one side's picks. When the last side that owes picks has locked in, both are revealed
    /// together and the combat resolves.
    ///
    /// # Errors
    /// `WrongStage` outside the assignment stage, `NothingToAssign` for a side with no choice to make,
    /// `AlreadyLocked` for a side that has locked in, and `Assignment` for picks that do not fit.
    pub fn submit_assignment(
        &mut self,
        side: Side,
        assignment: Assignment,
    ) -> Result<Update, SessionError> {
        let refusal = self.refusal();
        let Stage::Assign { owes, commits } = &mut self.stage else { return Err(refusal) };
        let at = index(side);
        if !owes[at] {
            return Err(SessionError::NothingToAssign(side));
        }
        if commits[at].is_some() {
            return Err(SessionError::AlreadyLocked(side));
        }
        let rules = self.record.rules();
        rules
            .validate_assignment(self.record.state(), side, &assignment)
            .map_err(SessionError::Assignment)?;
        commits[at] = Some(assignment);
        let update = Update { locked: Some(side), ..Update::default() };
        if owes.iter().zip(commits.iter()).any(|(&owe, commit)| owe && commit.is_none()) {
            return Ok(update);
        }
        // Everyone who owed picks has locked in: reveal them together.
        let picks = commits.map(Option::unwrap_or_default);
        let revealed = self.record.assign(picks).map_err(refused)?;
        self.ids.removed(revealed.removed());
        self.adopt(&revealed);
        let over = self.after_combat();
        Ok(Update { revealed: Some(revealed), over, ..update })
    }

    /// Says the interface has finished showing what happened, which opens the next decision windows.
    ///
    /// # Errors
    /// `WrongStage` unless the interface was showing something.
    pub fn presentation_done(&mut self) -> Result<Update, SessionError> {
        let Stage::Presenting(next) = self.stage else { return Err(self.refusal()) };
        let windows = match next {
            Next::Move => {
                let side = self.record.state().to_act();
                self.stage = Stage::Move(side);
                Side::BOTH.map(|s| s == side)
            }
            Next::Assign => {
                let strikers = self.record.rules().strikers(self.record.state());
                let owes = Side::BOTH.map(|side| strikers.choosers(side).next().is_some());
                self.stage = Stage::Assign { owes, commits: [None, None] };
                owes
            }
        };
        Ok(Update { windows: Some(windows), ..Update::default() })
    }

    /// Takes back the last action, with its combat and any picks locked in for it. The side that played
    /// it owes an action again.
    ///
    /// # Errors
    /// `UndoDisabled` unless the game allows undo, and `NothingToUndo` at the start.
    pub fn undo(&mut self) -> Result<Update, SessionError> {
        if !self.undo {
            return Err(SessionError::UndoDisabled);
        }
        let Some((_, kept)) = self.record.turns().split_last() else {
            return Err(SessionError::NothingToUndo);
        };
        // Replay every turn but the last: states are small, so rebuilding is simpler than keeping
        // snapshots, and at most a few hundred turns take well under a millisecond.
        let old = &self.record;
        let mut record =
            Record::new(old.rules().clone(), old.labels().clone(), old.position().copied())
                .map_err(refused)?;
        let mut ids = Ids::start(record.state());
        let mut before = *record.state();
        for turn in kept {
            before = *record.state();
            let report = record.push(turn.action, turn.picks).map_err(refused)?;
            ids.played(turn.action, record.rules().board());
            ids.removed(report.as_ref().map_or(&[], |r| r.removed()));
        }
        let side = record.state().to_act();
        // The turn taken back stays in the tree, as a variation.
        self.main.truncate(record.turns().len() + 1);
        (self.record, self.ids, self.before) = (record, ids, before);
        self.stage = Stage::Move(side);
        Ok(Update { windows: Some(Side::BOTH.map(|s| s == side)), ..Update::default() })
    }

    /// The game record so far (spec 5.6).
    pub fn record(&self) -> String {
        self.record.to_string()
    }

    /// Every position reached, and every variation tried (spec 9.3).
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The positions of the game as played, the start first.
    pub fn main_line(&self) -> &[usize] {
        &self.main
    }

    /// Plays `action` and then `picks` from the position numbered `at`, as a variation: the game itself
    /// is untouched.
    ///
    /// # Errors
    /// `LiveGame` in a game against the computer that is not over, `NoNode` for a number no position has,
    /// and the core's reason for an illegal action or ill-fitting picks.
    pub fn explore(
        &mut self,
        at: usize,
        action: Action,
        picks: [Assignment; 2],
    ) -> Result<usize, SessionError> {
        if !self.undo && !matches!(self.stage, Stage::Over(_)) {
            return Err(SessionError::LiveGame);
        }
        self.tree.play(self.record.rules(), at, action, picks).map_err(|e| match e {
            TreeError::NoNode => SessionError::NoNode,
            TreeError::Action(e) => SessionError::Action(e),
            TreeError::Assignment(e) => SessionError::Assignment(e),
        })
    }

    /// The legal actions from the position numbered `at`.
    ///
    /// # Errors
    /// `NoNode` for a number no position has.
    pub fn node_actions(&self, at: usize) -> Result<LegalActions<'_>, SessionError> {
        let node = self.tree.node(at).ok_or(SessionError::NoNode)?;
        Ok(self.record.rules().legal_actions(&node.state))
    }

    /// What `action` would lead to from the position numbered `at`.
    ///
    /// # Errors
    /// `NoNode` for a number no position has, and the core's reason for an illegal action.
    pub fn node_preview(&self, at: usize, action: Action) -> Result<Preview, SessionError> {
        let node = self.tree.node(at).ok_or(SessionError::NoNode)?;
        self.record.rules().preview(&node.state, action).map_err(SessionError::Action)
    }

    /// Adds the turn just resolved to the main line, as the record holds it.
    fn adopt(&mut self, report: &CombatReport) {
        let (Some(&turn), Some(&tip)) = (self.record.turns().last(), self.main.last()) else {
            return;
        };
        let node = self.tree.follow(tip, turn, report, *self.record.state(), self.ids.clone());
        self.main.push(node);
    }

    /// The stage after a combat has resolved: over if the rules ended the game, otherwise showing it.
    fn after_combat(&mut self) -> Option<Outcome> {
        let over = self.record.result();
        self.stage = over.map_or(Stage::Presenting(Next::Move), Stage::Over);
        over
    }

    /// Why a request that does not fit the stage is refused.
    const fn refusal(&self) -> SessionError {
        match self.stage {
            Stage::Over(_) => SessionError::GameOver,
            _ => SessionError::WrongStage,
        }
    }
}

/// The session's reason for a refusal the record reports.
fn refused(kind: RecordErrorKind) -> SessionError {
    match kind {
        RecordErrorKind::Action(e) => SessionError::Action(e),
        RecordErrorKind::Assignment(e) => SessionError::Assignment(e),
        _ => SessionError::WrongStage,
    }
}

/// A side's position in per-side arrays: Athens first.
const fn index(side: Side) -> usize {
    match side {
        Side::Athens => 0,
        Side::Sparta => 1,
    }
}
