//! Phalanx as a game for the search (spec 6.7).

use phalanx_core::{
    Action, Assignment, AssignmentError, Options, Outcome, Phase, Pick, Ruleset, Side, State,
    Strikers,
};
use phalanx_search::{Game, Node, Player as Seat, SplitMix64};

use crate::stand_in::all_left;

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
/// - Built with [`Phalanx::with_free_damage`], it is Diogenes v0.2's game: its [`Game::filter_pick`]
///   plays a side's only damaging option at a joint pick, whatever the search chose. The plain game,
///   [`Phalanx::new`]'s and the default, filters nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Phalanx {
    rules: Ruleset,
    /// Whether picks pass through Diogenes v0.2's free-damage filter.
    free_damage: bool,
}

impl Phalanx {
    /// Phalanx under `rules`.
    pub fn new(rules: Ruleset) -> Phalanx {
        Phalanx { rules, free_damage: false }
    }

    /// Phalanx under `rules`, with Diogenes v0.2's filter on picks (design-v3-diogenes-v0.2 D1, M3): where
    /// exactly one of a side's options at a joint pick deals damage to an enemy piece, the side plays it,
    /// whatever the search chose. Everything else is as in [`Phalanx::new`]'s game.
    pub fn with_free_damage(rules: Ruleset) -> Phalanx {
        Phalanx { rules, free_damage: true }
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

    /// Diogenes v0.2's filter (design-v3-diogenes-v0.2 M3): `side`'s option at the joint pick `s`, where
    /// the search chose `chosen`. Where exactly one of the side's options deals damage to an enemy piece,
    /// that option; otherwise `chosen`. Each option is judged whole, since strikes on one defender add
    /// up, and with the other side's strikers all sent front-left, since only a side's own strikes hit
    /// its enemies. A choice that deals damage stands, as does one past the side's options.
    fn free_damage_pick(&self, s: &State, side: Side, chosen: u32) -> u32 {
        let strikers = self.rules.strikers(s);
        let others = all_left(&strikers, side.other());
        let hurts = |option: u32| {
            let mine = picks(&strikers, side, option)?;
            let (athens, sparta) =
                if side == Side::Athens { (&mine, &others) } else { (&others, &mine) };
            let (_, report) = self.rules.resolve_combat(s, athens, sparta).ok()?;
            Some(report.hits().iter().any(|h| {
                h.damage > 0 && s.piece_at(h.defender).is_some_and(|(owner, _)| owner != side)
            }))
        };
        if hurts(chosen) != Some(false) {
            return chosen;
        }
        let mut only = None;
        for option in (0..1u32 << strikers.choosers(side).count()).filter(|&o| o != chosen) {
            if hurts(option) == Some(true) {
                if only.is_some() {
                    // Two deal damage: the search's choice stands.
                    return chosen;
                }
                only = Some(option);
            }
        }
        only.unwrap_or(chosen)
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

/// The side a search's player plays.
const fn side(seat: Seat) -> Side {
    match seat {
        Seat::First => Side::Athens,
        Seat::Second => Side::Sparta,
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

    /// In the game built with it, Diogenes v0.2's filter (design-v3-diogenes-v0.2 D1, M3): where exactly
    /// one of the player's options at the joint pick `s` deals damage to an enemy piece, that option,
    /// whatever the search chose. Otherwise, and in the plain game, `option`.
    fn filter_pick(&self, s: &State, player: Seat, option: u32) -> u32 {
        if !self.free_damage || s.phase() != Phase::Combat {
            return option;
        }
        self.free_damage_pick(s, side(player), option)
    }
}

#[cfg(test)]
mod tests {
    use super::Phalanx;
    use phalanx_core::{Action, Ruleset, Side, State};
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

    /// The seat of `side`: Athens is the first player.
    fn seat(side: Side) -> Player {
        if side == Side::Athens { Player::First } else { Player::Second }
    }

    /// `side`'s number of options at the joint pick `s`.
    fn options(game: &Phalanx, s: &State, side: Side) -> u32 {
        let Node::Joint(counts) = game.node(s) else { panic!("{}: no joint pick", show(game, s)) };
        counts[seat(side).index()]
    }

    /// The damage `side`'s strikes deal to enemy pieces at the joint pick `ppn`, for each of its options,
    /// with the other side's strikers all sent front-left.
    fn damage(game: &Phalanx, ppn: &str, side: Side) -> Vec<u32> {
        let s = at(game, ppn);
        let others = game.assignment(&s, side.other(), 0).expect("the other side's first option");
        (0..options(game, &s, side))
            .map(|option| {
                let mine = game.assignment(&s, side, option).expect("an option of the side");
                let (athens, sparta) =
                    if side == Side::Athens { (&mine, &others) } else { (&others, &mine) };
                let (_, report) = game.rules().resolve_combat(&s, athens, sparta).expect("picks");
                report
                    .hits()
                    .iter()
                    .filter(|h| s.piece_at(h.defender).is_some_and(|(owner, _)| owner != side))
                    .map(|h| u32::from(h.damage))
                    .sum()
            })
            .collect()
    }

    /// What `side` plays at the joint pick `ppn` for each of its options, after `game`'s filter.
    fn played(game: &Phalanx, ppn: &str, side: Side) -> Vec<String> {
        let s = at(game, ppn);
        (0..options(game, &s, side))
            .map(|option| {
                let picked = game.filter_pick(&s, seat(side), option);
                let picks = game.assignment(&s, side, picked).expect("an option of the side");
                game.rules().show(&(side, picks)).to_string()
            })
            .collect()
    }

    /// Diogenes v0.2's game under `rules` (design-v3-diogenes-v0.2 D1).
    fn filtered(rules: Ruleset) -> Phalanx {
        Phalanx::with_free_damage(rules)
    }

    /// Athens' e4 strikes e5's front for 0 or f5's side for 1: attack 2 half-points against front armor 1
    /// or side armor 0 (spec 3.3). Sparta's e5 strikes e4's front for 0 and has no choice.
    const ONE_HURTS: &str = "A C 5 0-0 AHe4N4 SHe5S4 SHf5SE4";

    /// The same, with f5 at 1 health: the strike on its side kills it.
    const ONE_KILLS: &str = "A C 5 0-0 AHe4N4 SHe5S4 SHf5SE1";

    /// e4 strikes e5's rear for 2 or f5's side for 1: both options deal damage.
    const BOTH_HURT: &str = "A C 5 0-0 AHe4N4 SHe5N4 SHf5SE4";

    /// Athens' c3 strikes c4's front for 0 or d4's side for 1, and g3 the front of g4 or h4, walled
    /// together with front armor 2, for 0 either way: two of the four assignments deal damage.
    const TWO_HURT: &str = "A C 5 0-0 AHc3N4 AHg3N4 SHc4S4 SHd4SE4 SHg4S4 SHh4S4";

    /// Athens' c3 and d3, each with two supporters facing its way, strike at 4 half-points. Sparta's c4,
    /// d4 and e4 face south in walls: front armor 2 at the ends and 3 at d4, walled on both flanks. One
    /// strike on any front does 0; c3 and d3 together on d4 do 1, 8 half-points against 6. Sparta's d4
    /// picks d3 or c3, walled with front armor 2, and with c4 or e4 beside it does 0 either way.
    const TOGETHER: &str = "A C 5 0-0 AHb2N4 AHc2N4 AHd2N4 AHc3N4 AHd3N4 SHc4S4 SHd4S4 SHe4S4";

    /// Both sides pick blind (design-diogenes' kills where both choose): Athens' e3 strikes e4's front for
    /// 0 or kills f4 through its rear, and Sparta's e7 strikes e6's front for 0 or kills d6 the same way.
    /// Each side's other striker hits a front for 0.
    const BLIND: &str = "A C 5 0-0 AHe3N4 AHd6S1 AHe6N4 SHe4S4 SHf4N1 SHe7S4";

    /// Game 3's position at turn 119 of Diogenes v0.1 against himself at 2,000,000 simulations, under
    /// rules v2 (design-v3-diogenes-v0.2): Athens' e5, on the centre, strikes at 4 half-points, e6's front
    /// (armor 3, walled on both flanks) or f6's (armor 2), and f5 strikes f6's at 2 either way. Only both
    /// on f6 deal damage, 1; he played e5>e6. Sparta's f6 does 0 at f5 or e5, and so does e6 beside it.
    const T119: &str = "A C 119 0-0 AHb1N4* AHc1N4* AHd1NW4* AHc2NE4 AHd2N4* AHe2NW4 AHd3SE4 AHe3SW4 AHc4N4 AHe5N4 AHf5NW4 SHd6S4 SHe6S4 SHf6S4 SHe7NE4 SHf7NW4 SHg7SE4 SHe8SE4* SHf8S4* SHg8SW4 SHf9SE4* SHg9S4*";

    #[test]
    fn the_fixtures_deal_the_damage_worked_out_by_hand() {
        let game = Phalanx::default();
        let athens = |ppn| damage(&game, ppn, Side::Athens);
        assert_eq!(athens(ONE_HURTS), [0, 1]);
        assert_eq!(athens(ONE_KILLS), [0, 1]);
        assert_eq!(athens(BOTH_HURT), [2, 1]);
        assert_eq!(athens(TWO_HURT), [0, 1, 0, 1]);
        assert_eq!(athens(TOGETHER), [0, 1, 0, 0]);
        assert_eq!(damage(&game, TOGETHER, Side::Sparta), [0, 0]);
        assert_eq!(athens(BLIND), [0, 2]);
        assert_eq!(damage(&game, BLIND, Side::Sparta), [0, 2]);
        for id in ["phalanx-v2", "phalanx-v3", "phalanx-v4"] {
            let game = Phalanx::new(id.parse().expect("a ruleset id"));
            assert_eq!(damage(&game, T119, Side::Athens), [0, 1], "{id}");
            assert_eq!(damage(&game, T119, Side::Sparta), [0, 0], "{id}");
        }
    }

    #[test]
    fn the_filter_plays_the_only_assignment_that_deals_damage() {
        let game = filtered(Ruleset::default());
        assert_eq!(played(&game, ONE_HURTS, Side::Athens), ["A: e4>f5", "A: e4>f5"]);
        assert_eq!(played(&game, ONE_KILLS, Side::Athens), ["A: e4>f5", "A: e4>f5"], "a kill");
        // Without the filter, each option plays itself.
        let plain = Phalanx::default();
        assert_eq!(played(&plain, ONE_HURTS, Side::Athens), ["A: e4>e5", "A: e4>f5"]);
        // Sparta has one option, and nothing to change.
        assert_eq!(game.filter_pick(&at(&game, ONE_HURTS), Player::Second, 0), 0);
    }

    #[test]
    fn strikes_on_one_defender_add_up() {
        // No single strike deals damage, so the assignment is judged whole: c3 and d3 on d4.
        let game = filtered(Ruleset::default());
        assert_eq!(played(&game, TOGETHER, Side::Athens), ["A: c3>d4 d3>d4"; 4]);
        assert_eq!(played(&game, TOGETHER, Side::Sparta), ["S: d4>d3", "S: d4>c3"]);
        for id in ["phalanx-v2", "phalanx-v3", "phalanx-v4"] {
            let game = filtered(id.parse().expect("a ruleset id"));
            assert_eq!(played(&game, T119, Side::Athens), ["A: e5>f6", "A: e5>f6"], "{id}");
            assert_eq!(played(&game, T119, Side::Sparta), ["S: f6>f5", "S: f6>e5"], "{id}");
        }
    }

    #[test]
    fn each_side_is_filtered_on_its_own() {
        let game = filtered(Ruleset::default());
        assert_eq!(played(&game, BLIND, Side::Athens), ["A: e3>f4", "A: e3>f4"]);
        assert_eq!(played(&game, BLIND, Side::Sparta), ["S: e7>d6", "S: e7>d6"]);
    }

    #[test]
    fn where_more_than_one_assignment_deals_damage_the_filter_stays_out() {
        // Even where the one chosen deals less than another, or none.
        let game = filtered(Ruleset::default());
        assert_eq!(played(&game, BOTH_HURT, Side::Athens), ["A: e4>e5", "A: e4>f5"]);
        assert_eq!(
            played(&game, TWO_HURT, Side::Athens),
            ["A: c3>c4 g3>g4", "A: c3>d4 g3>g4", "A: c3>c4 g3>h4", "A: c3>d4 g3>h4"]
        );
    }

    #[test]
    fn nothing_is_filtered_outside_a_combat_past_the_options_or_without_the_filter() {
        let rules = Ruleset::default();
        let game = filtered(rules.clone());
        let q39 = at(&game, Q39);
        assert_eq!(
            [game.filter_pick(&q39, Player::First, 0), game.filter_pick(&q39, Player::Second, 3)],
            [0, 3]
        );
        assert_eq!(game.filter_pick(&at(&game, ONE_HURTS), Player::First, 2), 2, "past e4's two");
        assert_eq!(Phalanx::default(), Phalanx::new(rules.clone()), "the plain game by default");
        assert_ne!(Phalanx::new(rules.clone()), filtered(rules));
    }
}
