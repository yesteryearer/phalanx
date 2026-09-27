//! Phalanx as a game for the search (spec 6.7).

use phalanx_core::{
    Action, Assignment, AssignmentError, Options, Outcome, Phase, Pick, Ruleset, Side, State,
    Strikers,
};
use phalanx_search::{Game, Node, Player as Seat, SplitMix64};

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
/// - A finished game is a [`Node::Over`] worth `1 − turn / 10,000` when Athens wins, the negation when
///   Sparta wins, and 0 for a draw: quicker wins count a little more (design-diogenes D7).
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

    /// `side`'s picks for `option` at the joint pick `s` (spec 6.7): bit j of the option sends the side's
    /// j-th striker with two targets, in tile order, front-left (0) or front-right (1). `None` outside
    /// phase C, or for an option of 2^k or more when the side has k such strikers.
    pub fn assignment(&self, s: &State, side: Side, option: u32) -> Option<Assignment> {
        if s.phase() != Phase::Combat {
            return None;
        }
        picks(&self.rules.strikers(s), side, option)
    }

    /// A uniform playout from `s` to the end of the game (spec 6.7), as Athens' payoff: what
    /// `phalanx_search::playout` does over this game, but without listing any actions.
    ///
    /// Each action is drawn with the core's `random_action`, which takes one draw or more; at a joint
    /// pick it draws below the first side's options, then below the second's. Both playouts draw every
    /// action and pick uniformly, but from the same seed they take different paths. `None` would mean a
    /// broken contract, which the core rules out.
    pub fn playout(&self, s: &State, rng: &mut SplitMix64) -> Option<f32> {
        let mut s = *s;
        loop {
            s = match self.node(&s) {
                Node::Over(payoff) => return Some(payoff),
                Node::Move(_) => {
                    let action = self.rules.random_action(&s, |n| draw(rng, n))?;
                    self.play(&s, action)?
                }
                Node::Joint([first, second]) => {
                    let picks = [draw(rng, first), draw(rng, second)];
                    self.play_joint(&s, picks)?
                }
            };
        }
    }
}

/// A uniform draw below `n`.
fn draw(rng: &mut SplitMix64, n: u32) -> u32 {
    u32::try_from(rng.below(u64::from(n))).unwrap_or(0)
}

/// The search's player for a side: Athens moves first.
const fn seat(side: Side) -> Seat {
    match side {
        Side::Athens => Seat::First,
        Side::Sparta => Seat::Second,
    }
}

/// A finished game's payoff to Athens (design-diogenes D7): `1 − turn / 10,000` for its win, the negation
/// for Sparta's, and 0 for a draw, where `turn` is the turn the game ended on. Quicker wins count a little
/// more, and slower losses a little less badly. The latest win, at turn 120, is still worth 0.988, more
/// than any heuristic value reaches.
pub(crate) fn payoff(outcome: Outcome, turn: u16) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a value in [0.988, 1) rounds to the nearest f32"
    )]
    let win = (1.0 - f64::from(turn) / 10_000.0) as f32;
    match outcome.winner {
        Some(Side::Athens) => win,
        Some(Side::Sparta) => -win,
        None => 0.0,
    }
}

/// `side`'s picks for `option`, among the combat's `strikers`: bit j for its j-th chooser in tile order.
fn picks(strikers: &Strikers, side: Side, option: u32) -> Option<Assignment> {
    let mut assignment = Assignment::new();
    let mut bit = 0u32;
    for st in strikers.choosers(side) {
        if let Options::Two { left, right } = st.options {
            let front_right = option.checked_shr(bit).unwrap_or(0) & 1 == 1;
            let _ = assignment
                .insert(Pick { striker: st.tile, target: if front_right { right } else { left } });
            bit += 1;
        }
    }
    // An option of 2^k or more names no way to send k strikers.
    (option.checked_shr(bit).unwrap_or(0) == 0).then_some(assignment)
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
            Phase::Over(outcome) => Node::Over(payoff(outcome, s.turn())),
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

    fn play_joint(&self, s: &State, [athens, sparta]: [u32; 2]) -> Option<State> {
        if s.phase() != Phase::Combat {
            return None;
        }
        let strikers = self.rules.strikers(s);
        let athens = picks(&strikers, Side::Athens, athens)?;
        let sparta = picks(&strikers, Side::Sparta, sparta)?;
        self.rules.resolve_combat(s, &athens, &sparta).ok().map(|(next, _)| next)
    }
}

#[cfg(test)]
mod tests {
    use super::Phalanx;
    use phalanx_core::{Action, Side, State};
    use phalanx_search::{Game, Node, Player, SplitMix64};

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
    fn an_option_becomes_a_sides_picks() {
        let game = Phalanx::default();
        let joint = after(&game, Q39, "g5-g6:NW");
        let picks = |side, option| {
            game.assignment(&joint, side, option).map(|a| game.rules().show(&(side, a)).to_string())
        };
        assert_eq!(picks(Side::Athens, 0).as_deref(), Some("A: g6>f6"));
        assert_eq!(picks(Side::Athens, 1).as_deref(), Some("A: g6>g7"));
        assert_eq!(picks(Side::Sparta, 0).as_deref(), Some("S: e5>e4"));
        assert_eq!(picks(Side::Sparta, 1).as_deref(), Some("S: e5>d4"));
        assert_eq!(picks(Side::Athens, 2), None, "past Athens' two options");
        let s = at(&game, "S C 8 0-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4");
        let sparta = |option| {
            game.assignment(&s, Side::Sparta, option)
                .map(|a| game.rules().show(&(Side::Sparta, a)).to_string())
        };
        assert_eq!(sparta(1).as_deref(), Some("S: d7>c6 e7>e6"));
        assert_eq!(sparta(2).as_deref(), Some("S: d7>d6 e7>d6"));
        assert_eq!(game.assignment(&at(&game, Q39), Side::Athens, 0), None, "no combat is pending");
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
    fn finished_games_are_worth_their_payoff_to_athens_quicker_wins_a_little_more() {
        let game = Phalanx::default();
        let centre = after(&game, "S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4", "i8:SW");
        assert_eq!(show(&game, &centre), "A E 21 5-0 AHa2N4 AHe5N4 SHh8S4 SHi8SW4 = A centre");
        assert_eq!(game.node(&centre), Node::Over(0.997_9), "1 − 21 / 10,000");
        // e6 turns to face e5's rear and strikes for 2, the last of Athens' health.
        let annihilated = after(&game, "S M 8 0-0 AHe5S2 SHe6N4", "e6:S");
        assert_eq!(show(&game, &annihilated), "S E 8 0-0 SHe6S4 = S annihilation");
        assert_eq!(game.node(&annihilated), Node::Over(-0.999_2), "Sparta wins at turn 8");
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

    /// `seed`'s generator after `draws` draws.
    fn advanced(seed: u64, draws: usize) -> u64 {
        let mut rng = SplitMix64::new(seed);
        for _ in 0..draws {
            rng.next_u64();
        }
        rng.state()
    }

    #[test]
    fn a_playout_draws_each_action_with_the_cores_sampler() {
        // Athens scores its fifth point at turn 21 whatever Sparta does, so a playout from turn 20 takes
        // one action. Sparta's h8 and i8 offer 42 candidates, 30 of them legal. Seed 0's first draw
        // below 42, 37, is legal, so the playout draws once; seed 9's first, 28, is i8's step off the
        // board, so it draws again and takes 31.
        let game = Phalanx::default();
        let s = at(&game, "S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4");
        for (seed, draws) in [(0, 1), (9, 2)] {
            let mut rng = SplitMix64::new(seed);
            assert_eq!(game.playout(&s, &mut rng), Some(0.997_9), "seed {seed}: won at turn 21");
            assert_eq!(rng.state(), advanced(seed, draws), "seed {seed} draws {draws} times");
        }
    }

    #[test]
    fn a_playout_draws_each_sides_pick_at_a_joint_position() {
        // At turn 120 this joint pick is the game's last decision. Athens' d6 has two options and
        // Sparta's d7 and e7 four between them; no combination kills, and Athens leads on points at the
        // round limit. So the playout draws below 2, then below 4, and Athens wins at turn 120.
        let game = Phalanx::default();
        let s = at(&game, "S C 120 1-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4");
        assert_eq!(game.node(&s), Node::Joint([2, 4]));
        let mut rng = SplitMix64::new(5);
        assert_eq!(game.playout(&s, &mut rng), Some(0.988));
        assert_eq!(rng.state(), advanced(5, 2));
    }

    #[test]
    fn a_playout_draws_the_first_sides_pick_first() {
        // Only Athens' e4 picks here: option 0 strikes e5's rear for 2, and option 1 kills f5 through its
        // side. At the round limit, with points level, more pieces wins: Sparta after option 0, and
        // nobody after option 1. Athens' pick is the first of the two draws. Seed 0's first draw below 2
        // is 1 and its second is 0; seed 3's are the other way round.
        let game = Phalanx::default();
        let s = at(&game, "S C 120 0-0 AHe4N4 SHe5N4 SHf5SE1");
        assert_eq!(game.node(&s), Node::Joint([2, 1]));
        for (seed, payoff) in [(0, 0.0), (3, -0.988)] {
            let mut rng = SplitMix64::new(seed);
            assert_eq!(game.playout(&s, &mut rng), Some(payoff), "seed {seed}");
            assert_eq!(rng.state(), advanced(seed, 2), "seed {seed}");
        }
    }

    #[test]
    fn a_playout_from_a_finished_game_draws_nothing() {
        let game = Phalanx::default();
        let mut rng = SplitMix64::new(1);
        let over = at(&game, "S E 8 0-0 SHe6S4 = S annihilation");
        assert_eq!(game.playout(&over, &mut rng), Some(-0.999_2));
        assert_eq!(rng.state(), advanced(1, 0));
    }
}
