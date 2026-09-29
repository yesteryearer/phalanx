//! The search on the toy games, whose answers are worked out by hand (design-diogenes 1.5).
//!
//! The answers are exact. The search's estimates converge on them, so each is checked within a stated
//! tolerance at a fixed budget and seed. Where a fact is structural (the budget, the order options are
//! tried in, the tree's size, determinism), it is checked exactly.
#![allow(clippy::float_cmp, reason = "the exact checks compare exact binary fractions")]

use phalanx_search::toys::{
    BIASED_RPS, Duel, DuelState, Explicit, FocusOrSplit, FocusState, HeavyPennies,
    HeavyPenniesState, MINIMAX, MOVE_THEN_JOINT, Nim, NimState, PENNIES, Spot,
};
use phalanx_search::{
    Evaluator, Game, Node, Player, Root, Search, SearchError, Settings, SplitMix64, draw, purify,
};

/// A guess of 0 everywhere: the search learns only from finished games.
struct Zero;

impl<G: Game> Evaluator<G> for Zero {
    fn value(&mut self, _: &G, _: &G::State) -> f32 {
        0.0
    }
}

/// A guess of ½ everywhere.
struct Half;

impl<G: Game> Evaluator<G> for Half {
    fn value(&mut self, _: &G, _: &G::State) -> f32 {
        0.5
    }
}

/// Living soldiers, the first player's less the second's, over 2: after the first round of the duel or of
/// focus or split, a tie whatever was picked.
struct Soldiers;

fn soldiers(health: [[u8; 2]; 2]) -> f32 {
    let living =
        |player: usize| f32::from(health[player].iter().map(|&h| u8::from(h > 0)).sum::<u8>());
    (living(0) - living(1)) / 2.0
}

impl Evaluator<Duel> for Soldiers {
    fn value(&mut self, _: &Duel, s: &DuelState) -> f32 {
        soldiers(s.health)
    }
}

impl Evaluator<FocusOrSplit> for Soldiers {
    fn value(&mut self, _: &FocusOrSplit, s: &FocusState) -> f32 {
        soldiers(s.health)
    }
}

fn with(simulations: u32) -> Settings {
    Settings { simulations, ..Settings::default() }
}

/// A search from `s`, which must keep the game's contract and hold at most a vertex a simulation (T4).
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

/// Both players' average mixes at the root, within `tolerance` of `expected`.
fn assert_mixes<G: Game>(s: &Search<G>, expected: [&[f64]; 2], tolerance: f64) {
    for (player, want) in Player::BOTH.into_iter().zip(expected) {
        let mut mix = Vec::new();
        s.mix(player, &mut mix);
        assert_eq!(mix.len(), want.len(), "{player:?}");
        assert!(
            mix.iter().zip(want).all(|(got, w)| (got - w).abs() < tolerance),
            "{player:?}'s mix {mix:?}, not {want:?} within {tolerance}"
        );
    }
}

fn close(value: f32, expected: f64, tolerance: f64) -> bool {
    (f64::from(value) - expected).abs() < tolerance
}

#[test]
fn the_settings_by_default() {
    // The budget and c_init are the acceptance sweep's choice (design-diogenes 5, BENCHMARKS.md).
    let d = Settings::default();
    assert_eq!(
        (d.simulations, d.c_init, d.c_base, d.even_share, d.table_limit),
        (3_000, 1.25, 19_652.0, 0.1, 64)
    );
    assert_eq!(*Search::<Nim>::new(with(7)).settings(), with(7));
}

#[test]
fn a_finished_root_needs_no_simulation() {
    // MINIMAX's spot 4 is a finished game worth 1 to the first player.
    let s = search(&MINIMAX, 4, with(100), &mut Zero, 1);
    assert_eq!(s.root(), Some(Root::Over(1.0)));
    assert_eq!((s.simulations(), s.nodes(), s.value(), s.best()), (0, 1, 1.0, None));
    assert_eq!(Search::<Nim>::new(with(1)).root(), None, "no root before the first run");
}

#[test]
fn the_budget_is_spent_exactly() {
    let nim = Nim { take: 3 };
    let seven = NimState { stones: 7, to_move: Player::First };
    let s = search(&nim, seven, with(100), &mut Zero, 1);
    assert_eq!(s.simulations(), 100);
    assert_eq!((0..3).map(|option| s.visits(option)).sum::<u32>(), 100);
    let none = search(&nim, seven, with(0), &mut Zero, 1);
    assert_eq!(none.root(), Some(Root::Move(Player::First)));
    assert_eq!((none.simulations(), none.nodes(), none.best(), none.value()), (0, 1, None, 0.0));
    assert_eq!(none.action(0), None, "no actions listed before the first simulation");
    // Where both pick, the mixes are even before the first simulation lays out the tallies.
    let unplayed = search(&PENNIES, 0, with(0), &mut Zero, 1);
    assert_eq!(unplayed.root(), Some(Root::Pair([2, 2])));
    for player in Player::BOTH {
        let mut mix = Vec::new();
        unplayed.mix(player, &mut mix);
        assert_eq!(mix, [0.5, 0.5], "{player:?}");
    }
}

#[test]
fn every_option_is_tried_once_before_any_is_tried_twice() {
    let three = search(&MINIMAX, 0, with(3), &mut Zero, 1);
    assert_eq!([0, 1, 2].map(|option| three.visits(option)), [1, 1, 1]);
    let four = search(&MINIMAX, 0, with(4), &mut Zero, 1);
    let mut visits = [0, 1, 2].map(|option| four.visits(option));
    visits.sort_unstable();
    assert_eq!(visits, [1, 1, 2]);
    // Where both pick, every combination once, row by row.
    let pennies = search(&PENNIES, 0, with(4), &mut Zero, 1);
    assert_eq!(pennies.root(), Some(Root::Pair([2, 2])));
    assert_eq!([0, 1, 2, 3].map(|option| pennies.visits(option)), [1, 1, 1, 1]);
    assert_eq!(
        [0, 1, 2, 3].map(|option| pennies.child_value(option)),
        [1.0, -1.0, -1.0, 1.0].map(Some)
    );
    assert_eq!(pennies.child_value(4), None);
    // No round of regret matching has been played yet, so the mixes are even.
    assert_mixes(&pennies, [&[0.5, 0.5], &[0.5, 0.5]], 1e-12);
    // What each root offers: no best option or action where both pick, and no mix where one chooses.
    assert_eq!((pennies.best(), pennies.action(0)), (None, None));
    let mut mix = vec![1.0];
    three.mix(Player::First, &mut mix);
    assert!(mix.is_empty());
}

/// The first player picks among three finished games worth 1/8, 1/2 and 1/4 (spots 1 to 3); in `LOW`, the
/// second player picks among 1/8, 1/2 and −1/4.
const HIGH: Explicit = Explicit(&[
    Spot::Move(Player::First, &[1, 2, 3]),
    Spot::Over(0.125),
    Spot::Over(0.5),
    Spot::Over(0.25),
]);
const LOW: Explicit = Explicit(&[
    Spot::Move(Player::Second, &[1, 2, 3]),
    Spot::Over(0.125),
    Spot::Over(0.5),
    Spot::Over(-0.25),
]);

#[test]
fn among_equal_visits_the_best_value_is_played() {
    // Three simulations give each option one visit; the best value to the chooser then decides.
    assert_eq!(search(&HIGH, 0, with(3), &mut Zero, 1).best(), Some(1));
    assert_eq!(search(&LOW, 0, with(3), &mut Zero, 1).best(), Some(2));
    // With more simulations the visits decide, and they follow the values.
    assert_eq!(search(&HIGH, 0, with(1_000), &mut Zero, 1).best(), Some(1));
    assert_eq!(search(&LOW, 0, with(1_000), &mut Zero, 1).best(), Some(2));
}

#[test]
fn the_same_seed_gives_the_same_search() {
    let report = |seed| {
        let s = search(&MOVE_THEN_JOINT, 0, with(2_000), &mut Zero, seed);
        let visits: Vec<u32> = (0..3).map(|option| s.visits(option)).collect();
        (visits, s.value().to_bits(), s.best())
    };
    assert_eq!(report(7), report(7));
    assert_eq!(report(7).0.iter().sum::<u32>(), 2_000, "the search ran");
    let mixes = |seed| {
        let s = search(&HeavyPennies, HeavyPenniesState::START, with(2_000), &mut Zero, seed);
        let mut both = [Vec::new(), Vec::new()];
        for (player, mix) in Player::BOTH.into_iter().zip(&mut both) {
            s.mix(player, mix);
        }
        (both.map(|mix| mix.iter().map(|w| w.to_bits()).collect::<Vec<_>>()), s.value().to_bits())
    };
    assert_eq!(mixes(3), mixes(3));
}

#[test]
fn minimax_takes_b_for_a_quarter() {
    let s = search(&MINIMAX, 0, with(3_000), &mut Zero, 1);
    assert_eq!(s.best(), Some(1), "B, not C, whose payoffs have the highest mean");
    assert!(close(s.value(), 0.25, 0.02), "{}", s.value());
}

#[test]
fn nim_takes_the_remainder() {
    let nim = Nim { take: 3 };
    for (stones, take) in [(5, 1), (6, 2), (7, 3)] {
        let s =
            search(&nim, NimState { stones, to_move: Player::First }, with(5_000), &mut Zero, 1);
        assert_eq!(s.best().and_then(|option| s.action(option)), Some(take), "{stones} stones");
        assert!(s.value() > 0.8, "{stones} stones: {}", s.value());
    }
    let lost =
        search(&nim, NimState { stones: 8, to_move: Player::First }, with(5_000), &mut Zero, 1);
    assert!(lost.value() < -0.8, "{}", lost.value());
    // From the second player's seat the value is still the first player's.
    let second =
        search(&nim, NimState { stones: 7, to_move: Player::Second }, with(5_000), &mut Zero, 1);
    assert_eq!(second.root(), Some(Root::Move(Player::Second)));
    assert_eq!(second.best().and_then(|option| second.action(option)), Some(3));
    assert!(second.value() < -0.8, "{}", second.value());
}

#[test]
fn pennies_mix_half_and_half() {
    let s = search(&PENNIES, 0, with(5_000), &mut Zero, 1);
    assert_mixes(&s, [&[0.5, 0.5], &[0.5, 0.5]], 0.03);
    assert!(close(s.value(), 0.0, 0.03), "{}", s.value());
    // Even mixes refine each combination about a quarter of the time.
    let visits = [0, 1, 2, 3].map(|option| s.visits(option));
    assert!(visits.iter().all(|&n| n > 1_000), "{visits:?}");
}

#[test]
fn biased_rock_paper_scissors_mixes_a_quarter_a_half_and_a_quarter() {
    let s = search(&BIASED_RPS, 0, with(20_000), &mut Zero, 1);
    assert_mixes(&s, [&[0.25, 0.5, 0.25], &[0.25, 0.5, 0.25]], 0.03);
    assert!(close(s.value(), 0.0, 0.03), "{}", s.value());
}

#[test]
fn a_move_is_worth_the_value_of_the_joint_pick_it_leads_to_not_its_average() {
    // L is worth −½ (its first row dominates), M −¼ (the second player alone picks), and R 0.
    let s = search(&MOVE_THEN_JOINT, 0, with(10_000), &mut Zero, 1);
    assert_eq!(s.best(), Some(2), "R, not L, whose payoffs have the highest mean");
    assert!(close(s.value(), 0.0, 0.05), "{}", s.value());
}

/// The first player takes a sure 7/16 (spot 1) or a joint pick worth ½ (spot 2), whose second row, −1, is
/// dominated. A tenth of even picks would give the pick a raw average of about 0.425, below 7/16.
const SURE_OR_PICK: Explicit = Explicit(&[
    Spot::Move(Player::First, &[1, 2]),
    Spot::Over(0.4375),
    Spot::Joint([2, 2], &[3, 3, 4, 4]),
    Spot::Over(0.5),
    Spot::Over(-1.0),
]);

#[test]
fn a_joint_pick_passes_up_its_tables_value() {
    let s = search(&SURE_OR_PICK, 0, with(5_000), &mut Zero, 1);
    assert_eq!(s.best(), Some(1), "the pick, worth ½");
    let pick = s.child_value(1).expect("a child for the pick");
    assert!(close(pick, 0.5, 0.02), "{pick}");
}

#[test]
fn a_new_joint_pick_is_worth_its_guess_and_plays_no_round() {
    // Four simulations try each combination of the start once. Both heads ends the game, +1; the other
    // three reach new joint picks where both choose, each worth the guess, ½.
    let four = search(&HeavyPennies, HeavyPenniesState::START, with(4), &mut Half, 1);
    assert_eq!([0, 1, 2, 3].map(|option| four.child_value(option)), [1.0, 0.5, 0.5, 0.5].map(Some));
    assert_eq!(four.value(), 0.625, "(1 + 3 × ½) / 4");
    // The fifth simulation plays the start's first round of regret matching+, from even mixes. Whichever
    // child it refines, the first player's regret then favours heads and the second's tails, and the sixth
    // plays those at weight 2 against the first round's 1: (½ + 2, ½) / 3. A round played anywhere else
    // on the start's tallies would shift the weights.
    let six = search(&HeavyPennies, HeavyPenniesState::START, with(6), &mut Half, 1);
    assert_mixes(&six, [&[5.0 / 6.0, 1.0 / 6.0], &[1.0 / 6.0, 5.0 / 6.0]], 1e-12);
}

#[test]
fn the_duel_hits_the_stronger_soldier() {
    let s = search(&Duel, DuelState::START, with(5_000), &mut Soldiers, 1);
    assert_eq!(s.root(), Some(Root::Pair([2, 2])));
    for player in Player::BOTH {
        let mut mix = Vec::new();
        s.mix(player, &mut mix);
        assert!(mix[0] > 0.9, "{player:?}: {mix:?}");
    }
    assert!(close(s.value(), 0.0, 0.05), "{}", s.value());
}

#[test]
fn heavy_pennies_mixes_as_the_damage_lands() {
    let heads = 5.0 / 13.0;
    let s = search(&HeavyPennies, HeavyPenniesState::START, with(20_000), &mut Zero, 1);
    assert_mixes(&s, [&[heads, 1.0 - heads], &[heads, 1.0 - heads]], 0.03);
    assert!(close(s.value(), 7.0 / 39.0, 0.03), "{}", s.value());
    let hurt = HeavyPenniesState { health: [1, 2] };
    let s = search(&HeavyPennies, hurt, with(20_000), &mut Zero, 1);
    assert_mixes(&s, [&[1.0 / 3.0, 2.0 / 3.0], &[1.0 / 3.0, 2.0 / 3.0]], 0.03);
    assert!(close(s.value(), -1.0 / 3.0, 0.03), "{}", s.value());
}

#[test]
fn focus_or_split_never_wastes_both_strikes() {
    let s = search(&FocusOrSplit, FocusState::START, with(5_000), &mut Soldiers, 1);
    assert_eq!(s.root(), Some(Root::Pick(Player::First)));
    assert!(matches!(s.best(), Some(0..=2)), "{:?}", s.best());
    assert!(s.visits(3) < 500, "both at Y: {} visits", s.visits(3));
    assert!(s.value() > 0.9, "{}", s.value());
}

#[test]
fn sampled_regret_matching_mixes_too() {
    // A table limit of 0 sends every joint pick where both choose to the sampled version. Its estimates
    // are noisy, and it settles on the equilibrium of the game with the even picks mixed in: for biased
    // rock-paper-scissors (0.241, 0.519, 0.241), within 0.02 of the answer. So it takes more simulations
    // than the table version, and a wider tolerance.
    let sampled = Settings { simulations: 200_000, table_limit: 0, ..Settings::default() };
    let s = search(&PENNIES, 0, sampled, &mut Zero, 1);
    assert_mixes(&s, [&[0.5, 0.5], &[0.5, 0.5]], 0.05);
    let s = search(&BIASED_RPS, 0, sampled, &mut Zero, 1);
    assert_mixes(&s, [&[0.25, 0.5, 0.25], &[0.25, 0.5, 0.25]], 0.05);
    assert!(close(s.value(), 0.0, 0.05), "{}", s.value());
    let s = search(&Duel, DuelState::START, sampled, &mut Soldiers, 1);
    for player in Player::BOTH {
        let mut mix = Vec::new();
        s.mix(player, &mut mix);
        assert!(mix[0] > 0.8, "{player:?}: {mix:?}");
    }
    let heads = 5.0 / 13.0;
    let s = search(&HeavyPennies, HeavyPenniesState::START, sampled, &mut Zero, 1);
    assert_mixes(&s, [&[heads, 1.0 - heads], &[heads, 1.0 - heads]], 0.05);
    assert!(close(s.value(), 7.0 / 39.0, 0.05), "{}", s.value());
}

/// A game that breaks its contract the way its name says, from state 0.
#[derive(Clone, Copy, Debug)]
enum Broken {
    /// A move with no actions.
    NoActions,
    /// A move whose one action is refused.
    RefusesMove,
    /// A joint pick where only the second player chooses, and its pick is refused.
    RefusesPick,
    /// A joint pick where both choose, and every combination is refused.
    RefusesPair,
    /// A joint pick with no option for the first player.
    NoOptions,
}

impl Game for Broken {
    type State = u8;
    type Action = u8;

    fn node(&self, _: &u8) -> Node {
        match self {
            Broken::NoActions | Broken::RefusesMove => Node::Move(Player::First),
            Broken::RefusesPick => Node::Joint([1, 2]),
            Broken::RefusesPair => Node::Joint([2, 2]),
            Broken::NoOptions => Node::Joint([0, 2]),
        }
    }

    fn actions(&self, _: &u8, out: &mut Vec<u8>) {
        out.clear();
        if matches!(self, Broken::RefusesMove) {
            out.push(1);
        }
    }

    fn play(&self, _: &u8, _: u8) -> Option<u8> {
        None
    }

    fn play_joint(&self, _: &u8, _: [u32; 2]) -> Option<u8> {
        None
    }
}

#[test]
fn a_game_that_breaks_its_contract_stops_the_search() {
    for (game, error) in [
        (Broken::NoActions, SearchError::NoActions),
        (Broken::RefusesMove, SearchError::Refused),
        (Broken::RefusesPick, SearchError::Refused),
        (Broken::RefusesPair, SearchError::Refused),
        (Broken::NoOptions, SearchError::NoOptions),
    ] {
        let mut s = Search::new(with(10));
        assert_eq!(s.run(&game, &0, &mut Zero, &mut SplitMix64::new(1)), Err(error), "{game:?}");
    }
}

#[test]
fn purify_drops_options_under_the_threshold() {
    let mut mix = [0.97, 0.02, 0.01];
    purify(&mut mix, 0.05);
    assert_eq!(mix, [1.0, 0.0, 0.0]);
    let mut mix = [0.5, 0.3, 0.2];
    purify(&mut mix, 0.05);
    assert_eq!(mix, [0.5, 0.3, 0.2], "nothing under 5%");
    let mut mix = [0.02, 0.04, 0.03];
    purify(&mut mix, 0.05);
    assert_eq!(mix, [0.0, 1.0, 0.0], "none reaches 5%: the heaviest alone");
    let mut mix = [1.0 / 32.0; 32];
    purify(&mut mix, 0.05);
    assert_eq!(mix[0], 1.0, "among equals, the first");
    assert_eq!(mix[1..].iter().sum::<f64>(), 0.0);
}

#[test]
fn draw_takes_the_first_option_whose_running_sum_passes() {
    let mix = [0.25, 0.5, 0.25];
    assert_eq!([0.0, 0.2, 0.25, 0.74, 0.75, 0.999].map(|u| draw(&mix, u)), [0, 0, 1, 1, 2, 2]);
    assert_eq!(draw(&[0.0, 1.0, 0.0], 0.0), 1, "never an option without weight");
    assert_eq!(draw(&[0.5, 0.5, 0.0], 1.0), 1, "past the end: the last with any weight");
    assert_eq!(draw(&[], 0.5), 0);
}

/// A toy whose picks pass through a last-line filter (design-v3-diogenes-v0.2 D2): a player's option
/// `from` is played as `to`, at every spot or only at `at`, and every call is counted.
struct Filtered {
    game: Explicit,
    filters: [Option<(u32, u32)>; 2],
    at: Option<u16>,
    calls: core::cell::Cell<u32>,
}

impl Filtered {
    fn new(game: Explicit, filters: [Option<(u32, u32)>; 2]) -> Filtered {
        Filtered { game, filters, at: None, calls: core::cell::Cell::new(0) }
    }

    /// The same filter, at spot `at` only.
    fn only_at(game: Explicit, at: u16, filters: [Option<(u32, u32)>; 2]) -> Filtered {
        Filtered { at: Some(at), ..Filtered::new(game, filters) }
    }
}

impl Game for Filtered {
    type State = u16;
    type Action = u16;

    fn node(&self, s: &u16) -> Node {
        self.game.node(s)
    }

    fn actions(&self, s: &u16, out: &mut Vec<u16>) {
        self.game.actions(s, out);
    }

    fn play(&self, s: &u16, a: u16) -> Option<u16> {
        self.game.play(s, a)
    }

    fn play_joint(&self, s: &u16, picks: [u32; 2]) -> Option<u16> {
        self.game.play_joint(s, picks)
    }

    fn filter_pick(&self, s: &u16, player: Player, option: u32) -> u32 {
        self.calls.set(self.calls.get() + 1);
        match self.filters[player.index()] {
            Some((from, to)) if from == option && self.at.is_none_or(|at| at == *s) => to,
            _ => option,
        }
    }
}

/// Only the first player picks: option 0 loses 1, and option 1 wins 1.
const ONE_PICK: Explicit =
    Explicit(&[Spot::Joint([2, 1], &[1, 2]), Spot::Over(-1.0), Spot::Over(1.0)]);

/// Each root option's visits and the root's value, as bits.
fn root<G: Game>(s: &Search<G>, options: u32) -> (Vec<u32>, u32) {
    ((0..options).map(|o| s.visits(o)).collect(), s.value().to_bits())
}

#[test]
fn the_filter_has_the_last_word_where_one_player_picks() {
    // Unfiltered, PUCT tries the losing option again now and then.
    let mut plain = Search::new(with(200));
    plain.run(&ONE_PICK, &0, &mut Zero, &mut SplitMix64::new(1)).unwrap();
    assert!(plain.visits(0) > 1, "{}", plain.visits(0));
    // Filtered, option 0 keeps its first visit only: every later choice of it is played as option 1.
    let game = Filtered::new(ONE_PICK, [Some((0, 1)), None]);
    let mut s = Search::new(with(200));
    s.run(&game, &0, &mut Zero, &mut SplitMix64::new(1)).unwrap();
    assert_eq!((s.visits(0), s.visits(1)), (1, 199));
    assert_eq!(game.calls.get(), 2, "once for each option, the first time PUCT chooses it");
    assert_eq!(s.best(), Some(1));
}

#[test]
fn the_filter_has_the_last_word_for_each_player_where_both_pick() {
    // Matching pennies, with the first player's 0 played as 1 and the second's 1 as 0. Every combination
    // is tried once; after that each draw is played as (1, 0), and the rest are not refined.
    let game = Filtered::new(PENNIES, [Some((0, 1)), Some((1, 0))]);
    let mut s = Search::new(with(200));
    s.run(&game, &0, &mut Zero, &mut SplitMix64::new(1)).unwrap();
    // The root's combinations row by row: (0, 0), (0, 1), (1, 0), (1, 1).
    assert_eq!(root(&s, 4).0, [1, 1, 197, 1]);
    assert_eq!(game.calls.get(), 4, "once for each player's option, the first time it is drawn");
}

#[test]
fn moves_never_pass_through_the_filter() {
    let game = Filtered::new(MINIMAX, [Some((0, 1)), Some((0, 1))]);
    let mut s = Search::new(with(300));
    s.run(&game, &0, &mut Zero, &mut SplitMix64::new(1)).unwrap();
    assert_eq!(game.calls.get(), 0);
    let mut plain = Search::new(with(300));
    plain.run(&MINIMAX, &0, &mut Zero, &mut SplitMix64::new(1)).unwrap();
    assert_eq!(root(&s, 3), root(&plain, 3), "and the search is the unfiltered one");
}

#[test]
fn a_filter_that_changes_nothing_leaves_the_search_as_it_was() {
    for (game, options) in [(ONE_PICK, 2), (PENNIES, 4), (BIASED_RPS, 9), (MOVE_THEN_JOINT, 3)] {
        let filtered = Filtered::new(game, [None, None]);
        let mut a = Search::new(with(500));
        a.run(&filtered, &0, &mut Zero, &mut SplitMix64::new(7)).unwrap();
        let mut b = Search::new(with(500));
        b.run(&game, &0, &mut Zero, &mut SplitMix64::new(7)).unwrap();
        assert_eq!(root(&a, options), root(&b, options), "{game:?}");
        assert_eq!(a.nodes(), b.nodes(), "{game:?}");
    }
}

#[test]
fn a_filter_past_the_options_stops_the_search() {
    // The first player's 0 played as 2, where it has two options; and the second's 0, at pennies.
    let one = Filtered::new(ONE_PICK, [Some((0, 2)), None]);
    let mut s = Search::new(with(200));
    assert_eq!(s.run(&one, &0, &mut Zero, &mut SplitMix64::new(1)), Err(SearchError::Filter));
    let both = Filtered::new(PENNIES, [None, Some((0, 2))]);
    let mut s = Search::new(with(200));
    assert_eq!(s.run(&both, &0, &mut Zero, &mut SplitMix64::new(1)), Err(SearchError::Filter));
}

/// The first player moves to one of two spots, each a pick where only it chooses: option 0 loses 1 and
/// option 1 wins 1, at both.
const TWO_PICKS: Explicit = Explicit(&[
    Spot::Move(Player::First, &[1, 2]),
    Spot::Joint([2, 1], &[3, 4]),
    Spot::Joint([2, 1], &[3, 4]),
    Spot::Over(-1.0),
    Spot::Over(1.0),
]);

#[test]
fn each_vertex_remembers_its_own_answers() {
    // The filter plays option 0 as 1 at spot 1 only. Spot 2 is the same pick, unfiltered, so PUCT tries
    // its option 0 again now and then, while spot 1's keeps its first try alone. The filter is asked once
    // for each option at each spot (design-v3-diogenes-v0.2 M5).
    let game = Filtered::only_at(TWO_PICKS, 1, [Some((0, 1)), None]);
    let mut s = Search::new(with(1_000));
    s.run(&game, &0, &mut Zero, &mut SplitMix64::new(1)).unwrap();
    let visits = |spot: u16| -> Vec<u32> {
        let at = s.children(0).find(|&v| s.vertex(v).is_some_and(|w| *w.state == spot)).unwrap();
        s.children(at).map(|child| s.vertex(child).unwrap().visits).collect()
    };
    let (one, two) = (visits(1), visits(2));
    assert_eq!(one[0], 1, "spot 1: {one:?}");
    assert!(two[0] > 1, "spot 2: {two:?}");
    assert_eq!(game.calls.get(), 4);
}
