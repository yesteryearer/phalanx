//! The window onto the search's tree (design-achilles 3.2): the last simulation's path, each vertex, how
//! each option is weighed, and the mixes where both pick; and that it agrees with what the search does.
#![allow(clippy::float_cmp, reason = "the exact checks compare exact binary fractions")]

use phalanx_search::toys::{
    BIASED_RPS, Explicit, FocusOrSplit, FocusState, HeavyPennies, HeavyPenniesState, MINIMAX,
    MOVE_THEN_JOINT,
};
use phalanx_search::{
    Choices, Evaluator, FirstPlay, Game, Player, Root, Search, Settings, SplitMix64, Weighed,
};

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

/// G1's weights: 0.2, 0.5 and 0.3 at MINIMAX's root once scaled, and equal weights below.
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

/// Focus or split's living soldiers, the first player's less the second's, over 2.
struct Soldiers;

impl Evaluator<FocusOrSplit> for Soldiers {
    fn value(&mut self, _: &FocusOrSplit, s: &FocusState) -> f32 {
        let living = |player: usize| {
            f32::from(s.health[player].iter().map(|&h| u8::from(h > 0)).sum::<u8>())
        };
        (living(0) - living(1)) / 2.0
    }
}

/// A guess of ½ everywhere.
struct Half;

impl<G: Game> Evaluator<G> for Half {
    fn value(&mut self, _: &G, _: &G::State) -> f32 {
        0.5
    }
}

const ALPHAZERO: FirstPlay = FirstPlay::Fixed(0.0);
const KATAGO: FirstPlay = FirstPlay::Reduced(0.2);

fn run<G: Game, E: Evaluator<G>>(
    game: &G,
    s: G::State,
    first_play: FirstPlay,
    simulations: u32,
    eval: &mut E,
) -> Search<G> {
    let mut search = Search::new(Settings { simulations, first_play, ..Settings::default() });
    search.run(game, &s, eval, &mut SplitMix64::new(1)).expect("the game keeps its contract");
    search
}

/// Each option's weighing at `at`, and the option the next simulation through it takes.
fn weighed<G: Game>(s: &Search<G>, at: usize) -> (Vec<Weighed>, Option<u32>) {
    let mut out =
        vec![Weighed { prior: 9.0, visits: 9, value: None, bonus: 9.0, score: 9.0, child: None }];
    let next = s.weigh(at, &mut out);
    (out, next)
}

fn near(got: f64, want: f64) -> bool {
    (got - want).abs() < 1e-12
}

#[test]
fn the_path_of_the_last_simulation() {
    // Under Diogenes' rule the first three trips create A, B and C (vertices 1 to 3). Trip 4 goes into A,
    // which lists its actions and creates its first child, spot 4 (vertex 4).
    assert_eq!(run(&MINIMAX, 0, FirstPlay::Untried, 4, &mut Zero).path(), [0, 1, 4]);
    assert!(run(&MINIMAX, 0, FirstPlay::Untried, 0, &mut Zero).path().is_empty());
    // G1: trip 5 goes through B (vertex 1) to spot 6 (vertex 3), which is over, and creates nothing; trip 6
    // creates A (vertex 5).
    assert_eq!(run(&MINIMAX, 0, ALPHAZERO, 5, &mut minimax_hunches()).path(), [0, 1, 3]);
    assert_eq!(run(&MINIMAX, 0, ALPHAZERO, 6, &mut minimax_hunches()).path(), [0, 5]);
}

#[test]
fn each_vertex_as_the_search_holds_it() {
    let s = run(&MINIMAX, 0, ALPHAZERO, 6, &mut minimax_hunches());
    let root = s.vertex(0).expect("the root");
    #[expect(clippy::cast_possible_truncation, reason = "the f32 the search narrows its mean to")]
    let sixth = (1.0_f64 / 6.0) as f32;
    assert_eq!(
        (*root.state, root.decides, root.option, root.visits, root.value),
        (0, Root::Move(Player::First), [0, 0], 6, sixth)
    );
    let b = s.vertex(1).expect("B");
    assert_eq!(
        (*b.state, b.decides, b.option, b.visits, b.value),
        (2, Root::Move(Player::Second), [1, 0], 4, 0.25)
    );
    let over = s.vertex(3).expect("spot 6");
    assert_eq!(
        (*over.state, over.decides, over.option, over.visits, over.value),
        (6, Root::Over(0.25), [0, 0], 2, 0.25)
    );
    assert_eq!(s.vertex(6), None, "past the end");
    // The root's children in the order they were created: B, C, then A.
    assert_eq!(s.children(0).collect::<Vec<_>>(), [1, 2, 5]);
    assert_eq!(s.children(1).collect::<Vec<_>>(), [3, 4], "spot 2's: spots 6 and 7");
    assert_eq!(s.children(9).count(), 0);
}

#[test]
fn a_guided_vertex_weighs_its_options_by_their_priors() {
    // G1 after two trips, at the root: the scores trip 3 compares (design-achilles 3.1).
    let s = run(&MINIMAX, 0, ALPHAZERO, 2, &mut minimax_hunches());
    let (options, next) = weighed(&s, 0);
    assert_eq!(next, Some(1), "trip 3 takes B");
    let want = [
        (0.2, 0, None, 0.353_596_564_996_768, None),
        (0.5, 1, Some(0.0), 0.441_995_706_245_960, Some(1)),
        (0.3, 1, Some(0.0), 0.265_197_423_747_576, Some(2)),
    ];
    assert_eq!(options.len(), 3);
    for (got, (prior, visits, value, bonus, child)) in options.iter().zip(want) {
        assert!(near(got.prior, prior) && near(got.bonus, bonus), "{got:?}");
        assert_eq!((got.visits, got.value, got.child), (visits, value, child), "{got:?}");
        assert!(
            near(got.score, bonus),
            "{got:?}: a value of 0, or the untried value 0, plus the bonus"
        );
    }
    // KataGo's rule after one trip: A and C count as 0 − 0.2·√0.5 (design-achilles 3.1, G2).
    let s = run(&MINIMAX, 0, KATAGO, 1, &mut minimax_hunches());
    let (options, next) = weighed(&s, 0);
    assert_eq!(next, Some(1), "trip 2 goes back into B");
    let scores = [0.108_598_996_889_457, 0.312_525_441_408_458, 0.233_609_173_452_840];
    for (got, want) in options.iter().zip(scores) {
        assert!(near(got.score, want), "{got:?}, not {want}");
    }
}

#[test]
fn diogenes_rule_weighs_equal_priors_and_tries_every_option_first() {
    // MINIMAX with the zero guess after four trips: every option tried, A twice (design-achilles 3.2, W5).
    let s = run(&MINIMAX, 0, FirstPlay::Untried, 4, &mut Zero);
    let (options, next) = weighed(&s, 0);
    assert_eq!(next, Some(0), "trip 5 takes A");
    let want = [
        (2, Some(0.5), 0.277_834_309_926_502_15, 0.777_834_309_926_502_2),
        (1, Some(0.0), 0.416_751_464_889_753_23, 0.416_751_464_889_753_23),
        (1, Some(0.0), 0.416_751_464_889_753_23, 0.416_751_464_889_753_23),
    ];
    for (got, (visits, value, bonus, score)) in options.iter().zip(want) {
        assert!(near(got.prior, 1.0 / 3.0), "{got:?}");
        assert_eq!((got.visits, got.value), (visits, value), "{got:?}");
        assert!(near(got.bonus, bonus) && near(got.score, score), "{got:?}");
    }
    // After one trip, B and C are untried: they come first, in order, whatever their scores.
    let s = run(&MINIMAX, 0, FirstPlay::Untried, 1, &mut Zero);
    let (options, next) = weighed(&s, 0);
    assert_eq!(next, Some(1), "the next untried option");
    assert!(options[0].score.is_finite());
    assert_eq!((options[1].score, options[2].score), (f64::INFINITY, f64::INFINITY));
    assert_eq!((options[1].value, options[1].child), (None, None));
}

#[test]
fn only_a_vertex_where_one_player_chooses_is_weighed() {
    let pennies = run(&BIASED_RPS, 0, ALPHAZERO, 10, &mut Zero);
    assert_eq!(weighed(&pennies, 0), (Vec::new(), None), "both pick at the root");
    let s = run(&MINIMAX, 0, FirstPlay::Untried, 3, &mut Zero);
    assert_eq!(weighed(&s, 1), (Vec::new(), None), "A is not yet expanded under Diogenes' rule");
    assert_eq!(weighed(&s, 7), (Vec::new(), None), "past the end");
    let over = run(&MINIMAX, 0, ALPHAZERO, 3, &mut minimax_hunches());
    assert_eq!(weighed(&over, 3), (Vec::new(), None), "spot 6 is over");
}

#[test]
fn the_mixes_where_both_pick() {
    // Biased rock-paper-scissors: nine trips try every combination once, and the tenth plays the first
    // round of regret matching+ from even mixes. Rock then carries all of both players' regret, so the
    // next draw takes it nine times in ten, plus its third of the even share; the average is still even.
    let s = run(&BIASED_RPS, 0, FirstPlay::Untried, 10, &mut Zero);
    let share = 0.1 / 3.0;
    for player in Player::BOTH {
        let mut current = Vec::new();
        s.mixes(0, player, true, &mut current);
        let want = [0.9 + share, share, share];
        assert!(current.iter().zip(want).all(|(&got, w)| near(got, w)), "{player:?}: {current:?}");
        let mut average = Vec::new();
        s.mixes(0, player, false, &mut average);
        assert!(average.iter().all(|&w| near(w, 1.0 / 3.0)), "{player:?}: {average:?}");
    }
    // Heavy pennies with the guess ½, after six trips: the averages of design-diogenes T18, which the
    // root's `mix` gives too.
    let heavy = run(&HeavyPennies, HeavyPenniesState::START, FirstPlay::Untried, 6, &mut Half);
    for (player, want) in
        Player::BOTH.into_iter().zip([[5.0 / 6.0, 1.0 / 6.0], [1.0 / 6.0, 5.0 / 6.0]])
    {
        let (mut average, mut root) = (Vec::new(), Vec::new());
        heavy.mixes(0, player, false, &mut average);
        heavy.mix(player, &mut root);
        assert_eq!(average, root, "{player:?}");
        assert!(average.iter().zip(want).all(|(&got, w)| near(got, w)), "{player:?}: {average:?}");
    }
    // Before the first simulation, a joint pick's tallies are not laid out: both mixes are even.
    let unplayed = run(&BIASED_RPS, 0, FirstPlay::Untried, 0, &mut Zero);
    for current in [true, false] {
        let mut mix = Vec::new();
        unplayed.mixes(0, Player::First, current, &mut mix);
        assert!(mix.iter().all(|&w| near(w, 1.0 / 3.0)), "{mix:?}");
    }
    // Anywhere else there is no mix.
    let mut out = vec![1.0];
    run(&MINIMAX, 0, ALPHAZERO, 3, &mut minimax_hunches()).mixes(0, Player::First, true, &mut out);
    assert!(out.is_empty());
}

/// For trips 1 to `trips`, that each step of trip k where one player chose took the option the window said
/// it would after k − 1; and that every trip had such a step once the root's options were listed, since each
/// root here is one.
fn agrees<G: Game, E: Evaluator<G>>(
    game: &G,
    s: G::State,
    first_play: FirstPlay,
    trips: u32,
    eval: &mut E,
) {
    for k in 1..=trips {
        let before = run(game, s, first_play, k - 1, eval);
        let after = run(game, s, first_play, k, eval);
        let mut checked = 0;
        for step in after.path().windows(2) {
            let (at, to) = (step[0], step[1]);
            if let (_, Some(next)) = weighed(&before, at) {
                let taken = after.vertex(to).expect("a vertex on the path").option[0];
                assert_eq!(taken, next, "{first_play:?}, trip {k}, at vertex {at}");
                checked += 1;
            }
        }
        // Under Diogenes' rule, the root lists its options on the first trip, so before it nothing is weighed.
        let listed = k > 1 || first_play != FirstPlay::Untried;
        assert!(checked > 0 || !listed, "{first_play:?}, trip {k}: no step was checked");
    }
}

#[test]
fn the_window_agrees_with_the_search() {
    for first_play in [FirstPlay::Untried, ALPHAZERO, KATAGO] {
        agrees(&MINIMAX, 0, first_play, 30, &mut minimax_hunches());
        agrees(&MOVE_THEN_JOINT, 0, first_play, 30, &mut Zero);
        agrees(
            &MOVE_THEN_JOINT,
            0,
            first_play,
            30,
            &mut Hunches(&[&[1.0, 6.0, 3.0], &[], &[5.0, 1.0]]),
        );
        agrees(&FocusOrSplit, FocusState::START, first_play, 30, &mut Soldiers);
    }
}
