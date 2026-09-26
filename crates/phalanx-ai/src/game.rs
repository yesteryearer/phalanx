//! Phalanx as a game for the search (spec 6.7).

use phalanx_core::{
    Action, Assignment, AssignmentError, Options, Outcome, Phase, Pick, Ruleset, Side, State,
    Strikers,
};
use phalanx_search::{Game, Node, Player as Seat};

/// Phalanx as the search sees it (spec 6.7), with Athens as the first player.
///
/// - A position awaiting an action is a [`Node::Move`], whose actions are the legal actions in index
///   order.
/// - **The assignment step is a decision.** When some striker of either side has two targets after an
///   action, the position is a [`Node::Joint`]. Each side's option is a number whose bit j picks the
///   target of its j-th such striker in tile order: 0 for front-left and 1 for front-right (the assignment
///   bits of spec 10.2). A side with k such strikers has 2^k options, and a side with none has one. Every
///   combination of both sides' picks reaches its own position.
/// - A combat in which no striker has two targets has nothing to decide, so [`Game::play`] resolves it
///   with the action.
/// - A finished game is a [`Node::Over`] worth +1 when Athens wins, −1 when Sparta wins and 0 for a draw.
/// - An illegal action, a pick past a side's options, or a call in the wrong phase gives `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Phalanx {
    rules: Ruleset,
}

impl Phalanx {
    /// Phalanx under `rules`.
    pub fn new(rules: Ruleset) -> Phalanx {
        Phalanx { rules }
    }

    /// The rules.
    pub const fn rules(&self) -> &Ruleset {
        &self.rules
    }
}

/// The search's player for a side: Athens moves first.
const fn seat(side: Side) -> Seat {
    match side {
        Side::Athens => Seat::First,
        Side::Sparta => Seat::Second,
    }
}

/// A finished game's payoff to Athens: +1 for its win, −1 for Sparta's, and 0 for a draw.
pub(crate) fn payoff(outcome: Outcome) -> f32 {
    match outcome.winner {
        Some(Side::Athens) => 1.0,
        Some(Side::Sparta) => -1.0,
        None => 0.0,
    }
}

/// How many strikers with two options each side has, Athens first.
fn choosers(strikers: &Strikers) -> [usize; 2] {
    Side::BOTH.map(|side| strikers.choosers(side).count())
}

impl Game for Phalanx {
    type State = State;
    type Action = Action;

    fn node(&self, s: &State) -> Node {
        match s.phase() {
            Phase::Move => Node::Move(seat(s.to_act())),
            Phase::Combat => Node::Joint(choosers(&self.rules.strikers(s)).map(|k| 1u32 << k)),
            Phase::Over(outcome) => Node::Over(payoff(outcome)),
        }
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        out.clear();
        out.extend(self.rules.legal_actions(s));
    }

    fn play(&self, s: &State, a: Action) -> Option<State> {
        let combat = self.rules.apply_action(s, a).ok()?;
        // Resolving without picks fails with `Missing` exactly when some striker has two options, so
        // this finds the strikers once, where checking for choosers first would find them twice.
        let none = Assignment::new();
        match self.rules.resolve_combat(&combat, &none, &none) {
            Ok((next, _)) => Some(next),
            Err(AssignmentError::Missing { .. }) => Some(combat),
            Err(_) => None,
        }
    }

    fn play_joint(&self, s: &State, picks: [u32; 2]) -> Option<State> {
        if s.phase() != Phase::Combat {
            return None;
        }
        let strikers = self.rules.strikers(s);
        let mut assignments = [Assignment::new(), Assignment::new()];
        for ((side, option), assignment) in Side::BOTH.into_iter().zip(picks).zip(&mut assignments)
        {
            let mut bit = 0u32;
            for st in strikers.choosers(side) {
                if let Options::Two { left, right } = st.options {
                    let target = if (option >> bit) & 1 == 0 { left } else { right };
                    let _ = assignment.insert(Pick { striker: st.tile, target });
                    bit += 1;
                }
            }
            // An option of 2^k or more names no way to send k strikers.
            if option >> bit != 0 {
                return None;
            }
        }
        self.rules.resolve_combat(s, &assignments[0], &assignments[1]).ok().map(|(next, _)| next)
    }
}

#[cfg(test)]
mod tests {
    use super::Phalanx;
    use phalanx_core::{Action, State};
    use phalanx_search::{Game, Node, Player};

    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    fn at(game: &Phalanx, ppn: &str) -> State {
        game.rules().parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"))
    }

    fn after(game: &Phalanx, ppn: &str, action: &str) -> State {
        let a: Action = game.rules().parse(action).unwrap_or_else(|e| panic!("{action}: {e:?}"));
        game.play(&at(game, ppn), a).unwrap_or_else(|| panic!("{action} is legal in {ppn}"))
    }

    fn show(game: &Phalanx, s: &State) -> String {
        game.rules().show(s).to_string()
    }

    #[test]
    fn a_position_awaiting_an_action_is_a_move() {
        let game = Phalanx::default();
        let start = game.rules().initial();
        assert_eq!(game.node(&start), Node::Move(Player::First));
        let mut actions = Vec::new();
        game.actions(&start, &mut actions);
        let named = |a: &Action| game.rules().show(a).to_string();
        assert_eq!(actions.len(), 221);
        assert_eq!((named(&actions[0]), named(&actions[220])), ("a1:NE".into(), "f2-h4:NW".into()));
        game.actions(&at(&game, Q39), &mut actions);
        assert_eq!(actions.len(), 98, "the buffer is cleared first");
    }

    #[test]
    fn a_combat_without_a_choice_resolves_with_the_action() {
        let game = Phalanx::default();
        let start = show(&game, &game.rules().initial());
        let next = after(&game, &start, "c2-c3:N");
        assert_eq!(
            show(&game, &next),
            "S M 2 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHd2N4* AHe2N4* AHf2N4* \
             AHc3N4 SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*"
        );
        assert_eq!(game.node(&next), Node::Move(Player::Second));
    }

    #[test]
    fn the_assignment_step_is_a_joint_pick_over_every_combination() {
        // After g5-g6:NW, Athens' g6 picks f6 (0) or g7 (1), and Sparta's e5 picks e4 (0) or d4 (1). In
        // every combination e5 takes 1 from d4 and e4; the picks decide whether f6 and e4 take 1 as well.
        let game = Phalanx::default();
        let joint = after(&game, Q39, "g5-g6:NW");
        assert_eq!(game.node(&joint), Node::Joint([2, 2]));
        let reached =
            |picks| show(&game, &game.play_joint(&joint, picks).expect("a pick it offers"));
        let with = |e4: u8, f6: u8| {
            format!(
                "S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N{e4} AHg6NW4 SHe5S1 SHc6S4 SHd6S4 SHf6S{f6} SHg7S4 SHe8S3"
            )
        };
        assert_eq!(reached([0, 0]), with(3, 3), "g6>f6 and e5>e4");
        assert_eq!(
            reached([0, 1]),
            with(4, 3),
            "g6>f6, and e5>d4 stopped by d4's front armor of 3"
        );
        assert_eq!(reached([1, 0]), with(3, 4), "g6>g7 stopped by g7's front, and e5>e4");
        assert_eq!(reached([1, 1]), with(4, 4), "neither takes damage");
        assert_eq!(game.play_joint(&joint, [2, 0]), None, "Athens has only two options");
        assert_eq!(game.play_joint(&joint, [0, 2]), None, "and so has Sparta");
    }

    #[test]
    fn a_side_without_a_choice_has_one_option() {
        let game = Phalanx::default();
        // Facing SW, g6 has only f6 in front; e5 still chooses.
        assert_eq!(game.node(&after(&game, Q39, "g5-g6:SW")), Node::Joint([1, 2]));
    }

    #[test]
    fn option_bits_follow_tile_order() {
        // Sparta's choosers are d7 (bit 0) and e7 (bit 1), each striking at 3 half-points with e8 behind.
        let game = Phalanx::default();
        let s = at(&game, "S C 8 0-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4");
        assert_eq!(game.node(&s), Node::Joint([2, 4]));
        // Option 1: d7 front-right at c6's side, e7 front-left at e6's side, 1 each.
        let reached = |picks| show(&game, &game.play_joint(&s, picks).expect("a pick it offers"));
        assert_eq!(reached([0, 1]), "A M 9 0-0 AHc6NW3 AHd6N4 AHe6NE3 SHd7S4 SHe7S4 SHe8S4");
        // Option 2: d7 front-left and e7 front-right, both at d6's front: 6 half-points against armor 1.
        assert_eq!(reached([0, 2]), "A M 9 0-0 AHc6NW4 AHd6N2 AHe6NE4 SHd7S4 SHe7S4 SHe8S4");
        assert_eq!(game.play_joint(&s, [0, 4]), None);
    }

    #[test]
    fn finished_games_are_worth_their_payoff_to_athens() {
        let game = Phalanx::default();
        let centre = after(&game, "S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4", "i8:SW");
        assert_eq!(show(&game, &centre), "A E 21 5-0 AHa2N4 AHe5N4 SHh8S4 SHi8SW4 = A centre");
        assert_eq!(game.node(&centre), Node::Over(1.0));
        // e6 turns to face e5's rear and strikes for 2, the last of Athens' health.
        let annihilated = after(&game, "S M 8 0-0 AHe5S2 SHe6N4", "e6:S");
        assert_eq!(show(&game, &annihilated), "S E 8 0-0 SHe6S4 = S annihilation");
        assert_eq!(game.node(&annihilated), Node::Over(-1.0));
        let drawn = after(&game, "S M 120 1-1 AHa2N4 SHi9S4", "i9:SW");
        assert_eq!(show(&game, &drawn), "S E 120 1-1 AHa2N4 SHi9SW4 = D round-limit");
        assert_eq!(game.node(&drawn), Node::Over(0.0));
    }

    #[test]
    fn what_a_position_does_not_offer_is_refused() {
        let game = Phalanx::default();
        let q39 = at(&game, Q39);
        let rules = game.rules();
        let illegal: Action = rules.parse("b3-c4:N").unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(game.play(&q39, illegal), None, "c4 is taken");
        assert_eq!(game.play_joint(&q39, [0, 0]), None, "no combat is pending");
        let joint = after(&game, Q39, "g5-g6:NW");
        let any: Action = rules.parse("g6:N").unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(game.play(&joint, any), None, "the picks come first");
        let mut actions = vec![any];
        game.actions(&joint, &mut actions);
        assert!(actions.is_empty(), "no actions while the picks are owed");
    }
}
