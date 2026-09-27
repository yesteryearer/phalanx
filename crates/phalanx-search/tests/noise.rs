//! Root noise in the search (spec 6.10, design-achilles-v0.1 2): where a network guides the search and one
//! player chooses at the root, the noise is mixed into the root's priors with the generator's first draws,
//! and nowhere else. Without it, every search is as before.
#![allow(
    clippy::float_cmp,
    reason = "the priors are compared bit for bit with the formula's arithmetic"
)]

use phalanx_search::toys::{Explicit, MINIMAX, MOVE_THEN_JOINT, PENNIES};
use phalanx_search::{
    Alpha, Choices, Evaluator, FirstPlay, Game, RootNoise, Search, SearchError, Settings,
    SplitMix64, Weighed, dirichlet,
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

/// MINIMAX's root weighed 2, 5 and 3, which scale to 0.2, 0.5 and 0.3, and its spots 1 to 3 weighed 1
/// and 3, 3 and 1, and 1, 2 and 1. `MOVE_THEN_JOINT`'s spot 2, where only Second picks, is weighed 3 and
/// 1 by the same table.
fn hunches() -> Hunches {
    Hunches(&[&[2.0, 5.0, 3.0], &[1.0, 3.0], &[3.0, 1.0], &[1.0, 2.0, 1.0]])
}

/// AlphaZero's noise: a quarter of each prior, at concentration 0.3.
const ALPHAZERO: RootNoise = RootNoise { weight: 0.25, alpha: Alpha::Fixed(0.3) };

fn settings(first_play: FirstPlay, simulations: u32, root_noise: Option<RootNoise>) -> Settings {
    Settings { simulations, first_play, root_noise, ..Settings::default() }
}

/// `(1 − weight) · p + weight · η` for each prior p, where η is the Dirichlet draw of concentration
/// `alpha` that `seed`'s generator makes first.
fn mixed(priors: &[f64], weight: f64, alpha: f64, seed: u64) -> Vec<f64> {
    let mut eta = Vec::new();
    dirichlet(alpha, priors.len(), &mut SplitMix64::new(seed), &mut eta);
    priors.iter().zip(&eta).map(|(p, e)| (1.0 - weight) * p + weight * e).collect()
}

/// The result of a search from `s` with `seed`, the root's priors after it, and the generator.
fn priors_after(
    toy: &Explicit,
    s: u16,
    settings: Settings,
    seed: u64,
) -> (Result<(), SearchError>, Vec<f64>, SplitMix64) {
    let mut search = Search::new(settings);
    let mut rng = SplitMix64::new(seed);
    let result = search.run(toy, &s, &mut hunches(), &mut rng);
    let mut weighed: Vec<Weighed> = Vec::new();
    let _ = search.weigh(0, &mut weighed);
    (result, weighed.iter().map(|w| w.prior).collect(), rng)
}

/// What a search from `s` found, from seed 5: the root's visits for its first `options` options, its
/// value's bits, the tree's size, and the generator after it.
fn report<G: Game, E: Evaluator<G>>(
    game: &G,
    s: G::State,
    settings: Settings,
    eval: &mut E,
    options: u32,
) -> (Vec<u32>, u32, usize, SplitMix64) {
    let mut search = Search::new(settings);
    let mut rng = SplitMix64::new(5);
    search.run(game, &s, eval, &mut rng).expect("the toys keep their contract");
    let visits = (0..options).map(|option| search.visits(option)).collect();
    (visits, search.value().to_bits(), search.nodes(), rng)
}

#[test]
fn searches_have_no_noise_by_default() {
    assert_eq!(Settings::default().root_noise, None);
}

#[test]
fn the_root_priors_take_the_generators_first_draws() {
    // Before the first simulation the root's priors, 0.2, 0.5 and 0.3, become (1 − ¼) · p + ¼ · η, with η
    // the Dirichlet draw that the search's own generator makes first: twelve numbers here.
    let alphazero = settings(FirstPlay::Fixed(0.0), 0, Some(ALPHAZERO));
    let (result, priors, after) = priors_after(&MINIMAX, 0, alphazero, 1);
    assert_eq!(result, Ok(()));
    assert_eq!(priors, mixed(&[0.2, 0.5, 0.3], 0.25, 0.3, 1));
    let mut drawn = SplitMix64::new(1);
    dirichlet(0.3, 3, &mut drawn, &mut Vec::new());
    assert_eq!(after, drawn, "the noise's draws, and nothing more");
    // Without noise, the priors are the network's, and nothing is drawn.
    let (_, plain, untouched) =
        priors_after(&MINIMAX, 0, settings(FirstPlay::Fixed(0.0), 0, None), 1);
    assert_eq!(plain, [0.2, 0.5, 0.3]);
    assert_eq!(untouched, SplitMix64::new(1));
}

#[test]
fn katagos_concentration_is_shared_among_the_roots_options() {
    // 10.83 over MINIMAX's three options is 3.61 each.
    let katago = RootNoise { weight: 0.25, alpha: Alpha::PerOption(10.83) };
    let (_, priors, _) =
        priors_after(&MINIMAX, 0, settings(FirstPlay::Reduced(0.2), 0, Some(katago)), 2);
    assert_eq!(priors, mixed(&[0.2, 0.5, 0.3], 0.25, 10.83 / 3.0, 2));
}

#[test]
fn at_weight_1_the_priors_are_the_draw() {
    let mut eta = Vec::new();
    dirichlet(0.3, 3, &mut SplitMix64::new(3), &mut eta);
    let all = RootNoise { weight: 1.0, alpha: Alpha::Fixed(0.3) };
    let (_, priors, _) =
        priors_after(&MINIMAX, 0, settings(FirstPlay::Fixed(0.0), 0, Some(all)), 3);
    assert_eq!(priors, eta);
}

#[test]
fn a_pick_where_one_player_chooses_takes_noise_too() {
    // MOVE_THEN_JOINT's spot 2: only Second picks, weighed 0.75 and 0.25.
    let alphazero = settings(FirstPlay::Fixed(0.0), 0, Some(ALPHAZERO));
    let (result, priors, _) = priors_after(&MOVE_THEN_JOINT, 2, alphazero, 4);
    assert_eq!(result, Ok(()));
    assert_eq!(priors, mixed(&[0.75, 0.25], 0.25, 0.3, 4));
}

#[test]
fn only_the_root_takes_noise() {
    // A search of 20 simulations from MINIMAX, all noise at the root: below it, every prior is the
    // network's.
    let all = RootNoise { weight: 1.0, alpha: Alpha::Fixed(0.3) };
    let mut search = Search::new(settings(FirstPlay::Fixed(0.0), 20, Some(all)));
    let mut rng = SplitMix64::new(6);
    search.run(&MINIMAX, &0, &mut hunches(), &mut rng).expect("MINIMAX keeps its contract");
    let mut weighed = Vec::new();
    // The root's priors are the draw itself...
    let _ = search.weigh(0, &mut weighed);
    let root: Vec<f64> = weighed.iter().map(|w| w.prior).collect();
    let mut eta = Vec::new();
    dirichlet(0.3, 3, &mut SplitMix64::new(6), &mut eta);
    assert_eq!(root, eta);
    // ...and every prior below it is the network's.
    let mut seen = 0;
    for at in 1..search.nodes() {
        let spot = *search.vertex(at).expect("a vertex of the tree").state;
        if search.weigh(at, &mut weighed).is_some() {
            let priors: Vec<f64> = weighed.iter().map(|w| w.prior).collect();
            let want: &[f64] = match spot {
                1 => &[0.25, 0.75],
                2 => &[0.75, 0.25],
                3 => &[0.25, 0.5, 0.25],
                other => panic!("spot {other} does not choose"),
            };
            assert_eq!(priors, want, "spot {spot}");
            seen += 1;
        }
    }
    // Every child the root has is one of the second player's spots, weighed above.
    assert_eq!(seen, search.children(0).count());
    assert!(seen > 0);
}

#[test]
fn diogenes_rule_draws_no_noise() {
    // Diogenes' untried-first rule has no priors to mix into: the same search, and the same stream.
    let with =
        report(&MINIMAX, 0, settings(FirstPlay::Untried, 100, Some(ALPHAZERO)), &mut hunches(), 3);
    let without = report(&MINIMAX, 0, settings(FirstPlay::Untried, 100, None), &mut hunches(), 3);
    assert_eq!(with, without);
}

#[test]
fn a_root_where_both_players_pick_draws_no_noise() {
    // Where both pick blind the search has no priors, so noise changes nothing.
    for first_play in [FirstPlay::Fixed(0.0), FirstPlay::Reduced(0.2)] {
        let noisy = settings(first_play, 2_000, Some(ALPHAZERO));
        let with = report(&PENNIES, 0, noisy, &mut hunches(), 4);
        let without = report(&PENNIES, 0, settings(first_play, 2_000, None), &mut hunches(), 4);
        assert_eq!(with, without, "{first_play:?}");
    }
}

#[test]
fn noise_that_is_not_noise_stops_a_guided_search() {
    let alphazero = |noise| settings(FirstPlay::Fixed(0.0), 10, Some(noise));
    for noise in [
        RootNoise { weight: 1.5, alpha: Alpha::Fixed(0.3) },
        RootNoise { weight: -0.5, alpha: Alpha::Fixed(0.3) },
        RootNoise { weight: 0.25, alpha: Alpha::Fixed(0.0) },
        RootNoise { weight: 0.25, alpha: Alpha::PerOption(f64::NAN) },
    ] {
        let (result, _, rng) = priors_after(&MINIMAX, 0, alphazero(noise), 1);
        assert_eq!(result, Err(SearchError::Noise), "{noise:?}");
        assert_eq!(rng, SplitMix64::new(1), "{noise:?}: nothing was drawn");
        // Where it is not used, it stops nothing.
        let (result, _, _) = priors_after(&PENNIES, 0, alphazero(noise), 1);
        assert_eq!(result, Ok(()), "{noise:?} at a pick where both choose");
        let untried = settings(FirstPlay::Untried, 10, Some(noise));
        let (result, _, _) = priors_after(&MINIMAX, 0, untried, 1);
        assert_eq!(result, Ok(()), "{noise:?} under Diogenes' rule");
    }
}

/// Weights of 0 for every option: priors the search refuses.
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
fn the_priors_are_checked_before_the_noise_is_mixed() {
    let bad = RootNoise { weight: 1.5, alpha: Alpha::Fixed(0.3) };
    for noise in [ALPHAZERO, bad] {
        let mut search = Search::new(settings(FirstPlay::Fixed(0.0), 10, Some(noise)));
        let mut rng = SplitMix64::new(1);
        assert_eq!(search.run(&MINIMAX, &0, &mut Nothing, &mut rng), Err(SearchError::Priors));
        assert_eq!(rng, SplitMix64::new(1), "{noise:?}: nothing was drawn");
    }
}

#[test]
fn new_settings_take_effect_at_the_next_run() {
    let full = settings(FirstPlay::Fixed(0.0), 10, None);
    let quick = settings(FirstPlay::Fixed(0.0), 3, Some(ALPHAZERO));
    let mut search = Search::new(full);
    let mut rng = SplitMix64::new(1);
    search.run(&MINIMAX, &0, &mut hunches(), &mut rng).expect("MINIMAX keeps its contract");
    assert_eq!(search.simulations(), 10);
    search.set_settings(quick);
    assert_eq!(*search.settings(), quick);
    search.run(&MINIMAX, &0, &mut hunches(), &mut rng).expect("MINIMAX keeps its contract");
    assert_eq!(search.simulations(), 3);
    assert_eq!([0, 1, 2].map(|option| search.visits(option)).iter().sum::<u32>(), 3);
    // The second run is the one a fresh search with the new settings makes from the same stream.
    let mut again = SplitMix64::new(1);
    let mut first = Search::new(full);
    first.run(&MINIMAX, &0, &mut hunches(), &mut again).expect("MINIMAX keeps its contract");
    let mut fresh = Search::new(quick);
    fresh.run(&MINIMAX, &0, &mut hunches(), &mut again).expect("MINIMAX keeps its contract");
    assert_eq!(
        [0, 1, 2].map(|option| fresh.visits(option)),
        [0, 1, 2].map(|option| search.visits(option))
    );
    assert_eq!(fresh.value().to_bits(), search.value().to_bits());
    assert_eq!(again, rng);
}
