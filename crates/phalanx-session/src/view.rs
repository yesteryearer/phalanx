//! What each viewer may see (design-m2-m3 section 1.3). A side never sees the other side's picks before
//! they are revealed; the combat both sides choose in is public.

use phalanx_core::{Action, Assignment, Outcome, Preview, Side, State};

use crate::ids::Ids;
use crate::session::{Next, Session, Stage};

/// Who is looking at the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewer {
    /// One side, which sees only its own picks.
    Side(Side),
    /// Both sides at once, as in local test games.
    Both,
}

/// The stage as a viewer may see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// The side owes an action.
    Move(Side),
    /// The interface is showing what just happened.
    Presenting(Next),
    /// The sides are choosing their targets.
    Assign {
        /// Whether each side, Athens then Sparta, has a choice to make.
        owes: [bool; 2],
        /// Whether each side has locked in, or had nothing to choose.
        locked: [bool; 2],
        /// The picks this viewer may see: its own side's, or both for both sides.
        commits: [Option<Assignment>; 2],
    },
    /// The game is over.
    Over(Outcome),
}

/// What a viewer may see of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    /// The position; with its combat pending while picks are owed.
    pub state: State,
    /// The stage.
    pub stage: Seen,
    /// Each piece's identifier.
    pub ids: Ids,
    /// The last action, and who played it.
    pub last: Option<(Side, Action)>,
    /// The record's turn lines.
    pub moves: Vec<String>,
    /// While picks are owed: the combat the last action led to, which both sides may see.
    pub combat: Option<Preview>,
    /// Whether an action can be taken back.
    pub undoable: bool,
}

impl Session {
    /// What `viewer` may see of the game.
    pub fn view(&self, viewer: Viewer) -> View {
        let record = &self.record;
        let may_see = |side: Side| viewer == Viewer::Both || viewer == Viewer::Side(side);
        let stage = match &self.stage {
            Stage::Move(side) => Seen::Move(*side),
            Stage::Presenting(next) => Seen::Presenting(*next),
            Stage::Assign { owes, commits } => Seen::Assign {
                owes: *owes,
                locked: [0, 1].map(|i| !owes[i] || commits[i].is_some()),
                commits: [(Side::Athens, commits[0]), (Side::Sparta, commits[1])]
                    .map(|(side, commit)| commit.filter(|_| may_see(side))),
            },
            Stage::Over(outcome) => Seen::Over(*outcome),
        };
        // The side that played the last turn: turns alternate from the start position's turn.
        let first = record.position().map_or(1, State::turn);
        let turns = record.turns();
        let last = turns.last().and_then(|turn| {
            let number = first + u16::try_from(turns.len() - 1).ok()?;
            Some((Side::to_act_on(number), turn.action))
        });
        let text = record.to_string();
        let moves = text.lines().filter(|line| !line.starts_with('[')).map(String::from).collect();
        let owed = matches!(self.stage, Stage::Assign { .. } | Stage::Presenting(Next::Assign));
        let combat = last
            .filter(|_| owed)
            .and_then(|(_, action)| record.rules().preview(&self.before, action).ok());
        View {
            state: *record.state(),
            stage,
            ids: self.ids.clone(),
            last,
            moves,
            combat,
            undoable: self.undo && !turns.is_empty(),
        }
    }
}
