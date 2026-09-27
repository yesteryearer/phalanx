//! The guided search on the toys (design-achilles 3.1): the search as Achilles runs it, with a
//! network's priors, trip by trip under AlphaZero's first-play rule and KataGo's. Every trip was worked
//! out by hand, independently of the code: the visits are exact, and the values exact binary fractions.
#![allow(clippy::float_cmp, reason = "the exact checks compare exact binary fractions")]

use phalanx_search::toys::{Explicit, MINIMAX, MOVE_THEN_JOINT, Nim, NimState, PENNIES};
use phalanx_search::{
    Choices, Evaluator, FirstPlay, Game, Player, Root, Search, SearchError, Settings, SplitMix64,
};

/// AlphaZero's first-play value: an untried option counts as an even result.
const ALPHAZERO: FirstPlay = FirstPlay::Fixed(0.0);

/// KataGo's: the position's own value, less 0.2 times the square root of the priors tried there.
const KATAGO: FirstPlay = FirstPlay::Reduced(0.2);

/// A guess of 0 everywhere, and weights per spot of an `Explicit` toy, by spot index: equal weights for
/// a spot with an empty list or none.
struct Hunches(&'static [&'static [f64]]);

impl Evaluator<Explicit> for Hunches {
    fn value(&mut self, _: &Explicit, _: &u16) -> f32 {
        0.0
    }

    fn evaluate(
        &mut self,
        _: &Explicit,
        s: &u16,
        choices: Choices<'_, u16>,
        priors: &mut Vec<f64>,
    ) -> f32 {
        priors.clear();
        match self.0.get(usize::from(*s)) {
            Some(weights) if !weights.is_empty() => priors.extend_from_slice(weights),
            _ => priors.resize(choices.count(), 1.0),
        }
        0.0
    }
}

/// G1's weights: 2, 5 and 3 at MINIMAX's root, which scale to 0.2, 0.5 and 0.3, and equal weights below.
fn minimax_hunches() -> Hunches {
    Hunches(&[&[2.0, 5.0, 3.0], &[1.0, 1.0], &[1.0, 1.0], &[1.0, 1.0, 1.0]])
}

/// A guess of 0 everywhere, with default priors.
struct Zero;

impl<G: Game> Evaluator<G> for Zero {
    fn value(&mut self, _: &G, _: &G::State) -> f32 {
        0.0
    }
}

fn guided(first_play: FirstPlay, simulations: u32) -> Settings {
    Settings { simulations, first_play, ..Settings::default() }
}

/// A search from `s`, which must keep the game's contract and hold at most a vertex a simulation.
fn search<G: Game, E: Evaluator<G>>(
    game: &G,
    s: G::State,
    settings: Settings,
    eval: &mut E,
    seed: u64,
) -> Search<G> {
    let mut search = Search::new(settings);
    search.run(game, &s, eval, &mut SplitMix64::new(seed)).expect("the game keeps its contract");
    let limit = usize::try_from(search.simulations()).unwrap() + 1;
    assert!(search.nodes() <= limit, "{} vertices for {} simulations", search.nodes(), limit - 1);
    search
}

fn close(value: f32, expected: f64, tolerance: f64) -> bool {
    (f64::from(value) - expected).abs() < tolerance
}

#[test]
fn diogenes_rule_is_the_default() {
    assert_eq!(Settings::default().first_play, FirstPlay::Untried);
}

#[test]
fn choices_say_who_chooses_and_among_how_many() {
    let moves = Choices::Actions(Player::First, &[4_u16, 5, 6]);
    assert_eq!((moves.player(), moves.count()), (Player::First, 3));
    let picks = Choices::<u16>::Picks(Player::Second, 4);
    assert_eq!((picks.player(), picks.count()), (Player::Second, 4));
}

/// A move that lists no actions: a broken game.
struct NoActions;

impl Game for NoActions {
    type State = u8;
    type Action = u8;

    fn node(&self, _: &u8) -> phalanx_search::Node {
        phalanx_search::Node::Move(Player::First)
    }

    fn actions(&self, _: &u8, out: &mut Vec<u8>) {
        out.clear();
    }

    fn play(&self, _: &u8, _: u8) -> Option<u8> {
        None
    }

    fn play_joint(&self, _: &u8, _: [u32; 2]) -> Option<u8> {
        None
    }
}

#[test]
fn a_guided_root_without_actions_stops_the_search() {
    // A guided search lists the root's actions before its first simulation.
    let mut s = Search::new(guided(ALPHAZERO, 3));
    assert_eq!(
        s.run(&NoActions, &0, &mut Zero, &mut SplitMix64::new(1)),
        Err(SearchError::NoActions)
    );
}

#[test]
fn alphazero_s_rule_follows_the_priors_trip_by_trip() {
    // After each trip, the root's children's visits (A, B, C), the tree's size, and B's value
    // (design-achilles 3.1, G1). Trip 1 ties at 0 and goes to the strongest prior, B. Trip 3 goes into B
    // and creates spot 6 (0.25); trip 4 creates spot 7 (0.5); trip 5 passes spot 6's 0.25 up again with
    // no new vertex; trip 6 creates A.
    let after = [
        ([0, 1, 0], 2, Some(0.0)),
        ([0, 1, 1], 3, Some(0.0)),
        ([0, 2, 1], 4, Some(0.125)),
        ([0, 3, 1], 5, Some(0.25)),
        ([0, 4, 1], 5, Some(0.25)),
        ([1, 4, 1], 6, Some(0.25)),
    ];
    for (trips, (visits, nodes, b)) in (1..).zip(after) {
        let s = search(&MINIMAX, 0, guided(ALPHAZERO, trips), &mut minimax_hunches(), 1);
        assert_eq!([0, 1, 2].map(|option| s.visits(option)), visits, "after {trips} trips");
        assert_eq!(s.nodes(), nodes, "after {trips} trips");
        assert_eq!(s.child_value(1), b, "B after {trips} trips");
    }
    let five = search(&MINIMAX, 0, guided(ALPHAZERO, 5), &mut minimax_hunches(), 1);
    assert_eq!(five.value(), 0.2, "(0 + 0 + 0.25 + 0.5 + 0.25) / 5");
    let six = search(&MINIMAX, 0, guided(ALPHAZERO, 6), &mut minimax_hunches(), 1);
    #[expect(clippy::cast_possible_truncation, reason = "the f32 the search narrows its mean to")]
    let sixth = (1.0_f64 / 6.0) as f32;
    assert_eq!(six.value(), sixth);
    assert_eq!(six.root(), Some(Root::Move(Player::First)));
}

#[test]
fn katago_s_rule_looks_deeper_before_it_looks_wider() {
    // Trip 2 goes back into B, since C's untried value is 0 − 0.2·√0.5, and creates spot 6 (0.25). Trip 3
    // then takes C (design-achilles 3.1, G2).
    let after = [([0, 1, 0], 2), ([0, 2, 0], 3), ([0, 2, 1], 4)];
    for (trips, (visits, nodes)) in (1..).zip(after) {
        let s = search(&MINIMAX, 0, guided(KATAGO, trips), &mut minimax_hunches(), 1);
        assert_eq!([0, 1, 2].map(|option| s.visits(option)), visits, "after {trips} trips");
        assert_eq!(s.nodes(), nodes, "after {trips} trips");
    }
    let three = search(&MINIMAX, 0, guided(KATAGO, 3), &mut minimax_hunches(), 1);
    assert_eq!(three.child_value(1), Some(0.125), "B: 0 and 0.25");
    #[expect(clippy::cast_possible_truncation, reason = "the f32 the search narrows its mean to")]
    let third = (0.25_f64 / 3.0) as f32;
    assert_eq!(three.value(), third);
}

#[test]
fn a_pick_where_one_player_chooses_follows_its_priors() {
    // MOVE_THEN_JOINT's spot 2: only Second picks, 0.25 or −0.25, with weights 3 and 1
    // (design-achilles 3.1, G3).
    let mut hunches = Hunches(&[&[], &[], &[3.0, 1.0]]);
    let after = [[1, 0], [1, 1], [1, 2], [2, 2], [2, 3]];
    for (trips, visits) in (1..).zip(after) {
        let s = search(&MOVE_THEN_JOINT, 2, guided(ALPHAZERO, trips), &mut hunches, 1);
        assert_eq!(s.root(), Some(Root::Pick(Player::Second)));
        assert_eq!([0, 1].map(|option| s.visits(option)), visits, "after {trips} trips");
    }
}

#[test]
fn picks_where_both_choose_are_searched_as_before() {
    // PENNIES' root is a joint pick where both choose: no priors, so every rule searches it alike.
    let report = |first_play| {
        let s = search(&PENNIES, 0, guided(first_play, 5_000), &mut Zero, 1);
        let mut mixes = [Vec::new(), Vec::new()];
        for (player, mix) in Player::BOTH.into_iter().zip(&mut mixes) {
            s.mix(player, mix);
        }
        let visits = [0, 1, 2, 3].map(|option| s.visits(option));
        (
            visits,
            s.value().to_bits(),
            mixes.map(|m| m.iter().map(|w| w.to_bits()).collect::<Vec<_>>()),
        )
    };
    let diogenes = report(FirstPlay::Untried);
    assert_eq!(report(ALPHAZERO), diogenes);
    assert_eq!(report(KATAGO), diogenes);
}

/// Weights of 0 for every option, which a guided search refuses.
struct Nothing;

impl Evaluator<Explicit> for Nothing {
    fn value(&mut self, _: &Explicit, _: &u16) -> f32 {
        0.0
    }

    fn evaluate(
        &mut self,
        _: &Explicit,
        _: &u16,
        choices: Choices<'_, u16>,
        priors: &mut Vec<f64>,
    ) -> f32 {
        priors.clear();
        priors.resize(choices.count(), 0.0);
        0.0
    }
}

#[test]
fn diogenes_rule_asks_for_no_priors() {
    // Under Untried the refused weights are never asked for: the same search as with the zero guess.
    let with = |eval: &mut dyn FnMut() -> Search<Explicit>| {
        let s = eval();
        ([0, 1, 2].map(|option| s.visits(option)), s.value().to_bits(), s.nodes())
    };
    let untried = Settings { simulations: 100, ..Settings::default() };
    assert_eq!(
        with(&mut || search(&MINIMAX, 0, untried, &mut Nothing, 1)),
        with(&mut || search(&MINIMAX, 0, untried, &mut Zero, 1))
    );
}

/// A guess of 0 everywhere, equal weights, and `weights` at spot `at`.
struct Bad {
    at: u16,
    weights: &'static [f64],
}

impl Evaluator<Explicit> for Bad {
    fn value(&mut self, _: &Explicit, _: &u16) -> f32 {
        0.0
    }

    fn evaluate(
        &mut self,
        _: &Explicit,
        s: &u16,
        choices: Choices<'_, u16>,
        priors: &mut Vec<f64>,
    ) -> f32 {
        priors.clear();
        if *s == self.at {
            priors.extend_from_slice(self.weights);
        } else {
            priors.resize(choices.count(), 1.0);
        }
        0.0
    }
}

#[test]
fn priors_that_are_not_probabilities_stop_the_search() {
    for weights in [
        &[1.0, 1.0][..],
        &[1.0, 1.0, 1.0, 1.0],
        &[1.0, -1.0, 1.0],
        &[1.0, f64::NAN, 1.0],
        &[f64::INFINITY, 1.0, 1.0],
        &[0.0, 0.0, 0.0],
        &[f64::MAX, f64::MAX, 1.0],
    ] {
        let mut s = Search::new(guided(ALPHAZERO, 10));
        let result = s.run(&MINIMAX, &0, &mut Bad { at: 0, weights }, &mut SplitMix64::new(1));
        assert_eq!(result, Err(SearchError::Priors), "{weights:?} at the root");
    }
    // With equal priors at the root, trip 1 creates A and trip 2 creates B, which is spot 2.
    let bad = || Bad { at: 2, weights: &[0.0, 0.0] };
    let mut s = Search::new(guided(ALPHAZERO, 1));
    assert_eq!(s.run(&MINIMAX, &0, &mut bad(), &mut SplitMix64::new(1)), Ok(()));
    let mut s = Search::new(guided(ALPHAZERO, 2));
    assert_eq!(s.run(&MINIMAX, &0, &mut bad(), &mut SplitMix64::new(1)), Err(SearchError::Priors));
}

/// Weights for taking 1, 2 or 3 stones in Nim, whatever the pile: its actions are listed in that order.
struct NimHunches([f64; 3]);

impl Evaluator<Nim> for NimHunches {
    fn value(&mut self, _: &Nim, _: &NimState) -> f32 {
        0.0
    }

    fn evaluate(
        &mut self,
        _: &Nim,
        _: &NimState,
        choices: Choices<'_, u8>,
        priors: &mut Vec<f64>,
    ) -> f32 {
        priors.clear();
        priors.extend(self.0.iter().take(choices.count()));
        0.0
    }
}

#[test]
fn the_search_overrules_bad_priors() {
    for first_play in [ALPHAZERO, KATAGO] {
        // 90% on C, whose value is −0.25: B, worth 0.25, still wins.
        let mut on_c = Hunches(&[&[1.0, 1.0, 18.0]]);
        let s = search(&MINIMAX, 0, guided(first_play, 3_000), &mut on_c, 1);
        assert_eq!(s.best(), Some(1), "{first_play:?}");
        assert!(close(s.value(), 0.25, 0.02), "{first_play:?}: {}", s.value());
        // 80% on L, whose payoffs have the highest mean but whose value is −½: R, worth 0.
        let mut on_l = Hunches(&[&[8.0, 1.0, 1.0]]);
        let s = search(&MOVE_THEN_JOINT, 0, guided(first_play, 10_000), &mut on_l, 1);
        assert_eq!(s.best(), Some(2), "{first_play:?}");
        assert!(close(s.value(), 0.0, 0.05), "{first_play:?}: {}", s.value());
        // 80% on taking 1 from 7 stones: taking 3 wins.
        let seven = NimState { stones: 7, to_move: Player::First };
        let nim = Nim { take: 3 };
        let s = search(&nim, seven, guided(first_play, 5_000), &mut NimHunches([8.0, 1.0, 1.0]), 1);
        assert_eq!(s.best().and_then(|option| s.action(option)), Some(3), "{first_play:?}");
        assert!(s.value() > 0.8, "{first_play:?}: {}", s.value());
    }
}

#[test]
fn a_guided_search_spends_its_budget_and_repeats_itself() {
    for first_play in [ALPHAZERO, KATAGO] {
        let s = search(&MINIMAX, 0, guided(first_play, 100), &mut minimax_hunches(), 1);
        assert_eq!(s.simulations(), 100, "{first_play:?}");
        assert_eq!([0, 1, 2].map(|option| s.visits(option)).iter().sum::<u32>(), 100);
        let report = |seed| {
            let s = search(&MOVE_THEN_JOINT, 0, guided(first_play, 2_000), &mut Zero, seed);
            ([0, 1, 2].map(|option| s.visits(option)), s.value().to_bits(), s.best(), s.nodes())
        };
        assert_eq!(report(7), report(7), "{first_play:?}");
        let none = search(&MINIMAX, 0, guided(first_play, 0), &mut minimax_hunches(), 1);
        assert_eq!((none.simulations(), none.nodes(), none.best()), (0, 1, None));
        assert_eq!(none.action(1), Some(1), "the root's actions are listed before the first trip");
    }
}
