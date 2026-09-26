//! The move tree (spec 9.3): every position the game has reached, and every variation tried from them.

use phalanx_core::{
    Action, ActionError, Assignment, AssignmentError, CombatReport, Ruleset, State, Turn,
};

use crate::ids::Ids;

/// A position in the tree, and how it was reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// The position it follows; none for the start.
    pub parent: Option<usize>,
    /// The turn played from the parent, and what its combat did.
    pub turn: Option<(Turn, CombatReport)>,
    /// The position after the turn: awaiting an action, or over.
    pub state: State,
    /// Each piece's identifier here.
    pub ids: Ids,
    /// The positions played from here, in the order they were first reached.
    pub children: Vec<usize>,
}

/// Why a turn could not be played in the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeError {
    /// No node has that number.
    NoNode,
    /// The action is not legal there.
    Action(ActionError),
    /// The picks do not fit the combat.
    Assignment(AssignmentError),
}

/// Every position reached, as a tree rooted at the start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    /// A tree holding only the start.
    pub(crate) fn new(start: State) -> Tree {
        let root = Node {
            parent: None,
            turn: None,
            state: start,
            ids: Ids::start(&start),
            children: Vec::new(),
        };
        Tree { nodes: vec![root] }
    }

    /// Every node, the start first.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The node numbered `at`.
    pub fn node(&self, at: usize) -> Option<&Node> {
        self.nodes.get(at)
    }

    /// The child of `at` reached by `turn`, which led to `state` with `report`, adding it if it is new.
    /// The session adopts each turn of the game this way, having resolved it already.
    pub(crate) fn follow(
        &mut self,
        at: usize,
        turn: Turn,
        report: &CombatReport,
        state: State,
        ids: Ids,
    ) -> usize {
        if let Some(child) = self.child(at, turn) {
            return child;
        }
        let number = self.nodes.len();
        self.nodes.push(Node {
            parent: Some(at),
            turn: Some((turn, *report)),
            state,
            ids,
            children: Vec::new(),
        });
        if let Some(parent) = self.nodes.get_mut(at) {
            parent.children.push(number);
        }
        number
    }

    /// Plays `action` from `at`, then its combat with `picks`: the child already there for that turn,
    /// or a new one.
    ///
    /// # Errors
    /// `NoNode` for a number no node has, and the core's reason for an illegal action or ill-fitting
    /// picks.
    pub(crate) fn play(
        &mut self,
        rules: &Ruleset,
        at: usize,
        action: Action,
        picks: [Assignment; 2],
    ) -> Result<usize, TreeError> {
        let node = self.nodes.get(at).ok_or(TreeError::NoNode)?;
        let turn = Turn { action, picks };
        if let Some(child) = self.child(at, turn) {
            return Ok(child);
        }
        let board = rules.apply_action(&node.state, action).map_err(TreeError::Action)?;
        let (state, report) =
            rules.resolve_combat(&board, &picks[0], &picks[1]).map_err(TreeError::Assignment)?;
        let mut ids = node.ids.after(action, rules.board());
        ids.removed(report.removed());
        Ok(self.follow(at, turn, &report, state, ids))
    }

    /// The child of `at` that `turn` reached, if one did.
    fn child(&self, at: usize, turn: Turn) -> Option<usize> {
        let children = &self.nodes.get(at)?.children;
        children
            .iter()
            .copied()
            .find(|&c| self.nodes.get(c).and_then(|n| n.turn).map(|(t, _)| t) == Some(turn))
    }
}

#[cfg(test)]
mod tests {
    use phalanx_core::{Options, Pick, Ruleset, Side};

    use super::*;

    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    fn picks(rules: &Ruleset, athens: &str, sparta: &str) -> [Assignment; 2] {
        let one = |text: &str| {
            if text.is_empty() {
                Assignment::new()
            } else {
                rules.parse::<(Side, Assignment)>(text).unwrap().1
            }
        };
        [one(athens), one(sparta)]
    }

    /// Each side's picks with every two-target striker taking its front-left target.
    fn front_left(rules: &Ruleset, board: &State) -> [Assignment; 2] {
        let strikers = rules.strikers(board);
        Side::BOTH.map(|side| {
            let mut chosen = Assignment::new();
            for st in strikers.choosers(side) {
                if let Options::Two { left, .. } = st.options {
                    assert!(chosen.insert(Pick { striker: st.tile, target: left }));
                }
            }
            chosen
        })
    }

    #[test]
    fn the_tree_starts_with_the_start() {
        let rules = Ruleset::default();
        let start: State = rules.parse(Q39).unwrap();
        let tree = Tree::new(start);
        assert_eq!(
            tree.nodes(),
            [Node {
                parent: None,
                turn: None,
                state: start,
                ids: Ids::start(&start),
                children: vec![]
            }]
        );
        assert_eq!(tree.node(0), tree.nodes().first());
        assert_eq!(tree.node(1), None);
    }

    #[test]
    fn a_turn_adds_a_child_once_and_a_different_turn_branches() {
        let rules = Ruleset::default();
        let t = |n: &str| rules.board().parse_tile(n).unwrap();
        // With e5 on its last health, so the 1 it takes from d4 and e4 fells it. Its own strike, from
        // the centre, still takes 1 from e4.
        let start: State = rules.parse(&Q39.replace("SHe5S2", "SHe5S1")).unwrap();
        let mut tree = Tree::new(start);
        let action: Action = rules.parse("g5-g6:NW").unwrap();
        let chosen = picks(&rules, "A: g6>f6", "S: e5>e4");
        assert_eq!(tree.play(&rules, 0, action, chosen), Ok(1));
        let node = tree.node(1).unwrap();
        let (turn, report) = node.turn.unwrap();
        assert_eq!(
            (node.parent, turn, report.removed()),
            (Some(0), Turn { action, picks: chosen }, &[t("e5")][..])
        );
        assert_eq!(
            rules.show(&node.state).to_string(),
            "S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N3 AHg6NW4 SHc6S4 SHd6S4 SHf6S3 SHg7S4 SHe8S3"
        );
        assert_eq!(
            (node.ids.of(t("g6")), node.ids.of(t("e5")), node.ids.tile_of(6)),
            (Some(5), None, None)
        );
        // The same turn again follows the child already there; other picks start a variation.
        assert_eq!(tree.play(&rules, 0, action, chosen), Ok(1));
        assert_eq!(tree.play(&rules, 0, action, picks(&rules, "A: g6>g7", "S: e5>e4")), Ok(2));
        assert_eq!(tree.node(0).unwrap().children, [1, 2]);
        let after = tree.node(1).unwrap().state;
        let reply = rules.legal_actions(&after).next().unwrap();
        let board = rules.apply_action(&after, reply).unwrap();
        assert_eq!(tree.play(&rules, 1, reply, front_left(&rules, &board)), Ok(3));
        assert_eq!(
            (tree.node(3).unwrap().parent, tree.node(1).unwrap().children.clone()),
            (Some(1), vec![3])
        );
        assert_eq!(tree.nodes().len(), 4);
    }

    #[test]
    fn a_turn_that_does_not_fit_is_refused_and_adds_nothing() {
        let rules = Ruleset::default();
        let start: State = rules.parse(Q39).unwrap();
        let mut tree = Tree::new(start);
        let action: Action = rules.parse("g5-g6:NW").unwrap();
        let none = [Assignment::new(); 2];
        assert_eq!(tree.play(&rules, 9, action, none), Err(TreeError::NoNode));
        assert_eq!(
            tree.play(&rules, 0, rules.parse("b3-c4:N").unwrap(), none),
            Err(TreeError::Action(ActionError::IllegalStep))
        );
        assert!(matches!(
            tree.play(&rules, 0, action, none),
            Err(TreeError::Assignment(AssignmentError::Missing { .. }))
        ));
        assert_eq!(tree.nodes().len(), 1);
    }

    #[test]
    fn a_turn_the_session_already_resolved_is_adopted_as_it_is() {
        let rules = Ruleset::default();
        let start: State = rules.parse(Q39).unwrap();
        let mut tree = Tree::new(start);
        let action: Action = rules.parse("g5-g6:NW").unwrap();
        let chosen = picks(&rules, "A: g6>f6", "S: e5>e4");
        let board = rules.apply_action(&start, action).unwrap();
        let (after, report) = rules.resolve_combat(&board, &chosen[0], &chosen[1]).unwrap();
        let ids = Ids::start(&start).after(action, rules.board());
        let turn = Turn { action, picks: chosen };
        assert_eq!(tree.follow(0, turn, &report, after, ids.clone()), 1);
        assert_eq!(tree.follow(0, turn, &report, after, ids), 1);
        assert_eq!(tree.play(&rules, 0, action, chosen), Ok(1));
        assert_eq!(tree.node(1).unwrap().state, after);
    }
}
