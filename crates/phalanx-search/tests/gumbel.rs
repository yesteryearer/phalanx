//! The Gumbel rules on the toys (design-gumbel 5): the root's candidates and halving, the finalist, the
//! improved policy as the lesson, and the interior rule, worked out by hand where the draws are off and
//! checked for their invariants where they are on. Diogenes' and the first runs' searches do not change.
#![allow(clippy::float_cmp, reason = "the exact checks compare exact binary fractions")]

use phalanx_search::toys::{Explicit, MINIMAX, MOVE_THEN_JOINT, Nim, NimState, PENNIES, Spot};
use phalanx_search::{
    Choices, Evaluator, FirstPlay, Game, Gumbel, InteriorRule, Player, Root, RootNoise, RootRule,
    Search, SearchError, Settings, SplitMix64, Weighed,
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

/// Weights 2, 5 and 3 at the root, which scale to 0.2, 0.5 and 0.3, and equal weights below.
fn root_hunches() -> Hunches {
    Hunches(&[&[2.0, 5.0, 3.0], &[1.0, 1.0], &[1.0, 1.0], &[1.0, 1.0, 1.0]])
}

/// A guess of 0 everywhere, with default priors.
struct Zero;

impl<G: Game> Evaluator<G> for Zero {
    fn value(&mut self, _: &G, _: &G::State) -> f32 {
        0.0
    }
}

/// Three moves that all end the game level: a position where no option is better than another.
const FLAT: Explicit = Explicit(&[
    Spot::Move(Player::First, &[1, 2, 3]),
    Spot::Over(0.0),
    Spot::Over(0.0),
    Spot::Over(0.0),
]);

/// A guided search under the Gumbel root, with `k` candidates, and the interior rule asked for.
fn gumbel(simulations: u32, k: u32, noise: bool, interior: InteriorRule) -> Settings {
    Settings {
        simulations,
        first_play: FirstPlay::Fixed(0.0),
        root: RootRule::Gumbel,
        interior,
        gumbel: Gumbel { candidates: k, noise, ..Gumbel::default() },
        ..Settings::default()
    }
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

fn close(value: f64, expected: f64, tolerance: f64) -> bool {
    (value - expected).abs() <= tolerance
}

fn target_of<G: Game>(search: &mut Search<G>) -> Vec<f64> {
    let mut out = Vec::new();
    search.target(&mut out);
    out
}

#[test]
fn puct_is_the_default_at_the_root_and_below() {
    let settings = Settings::default();
    assert_eq!((settings.root, settings.interior), (RootRule::Puct, InteriorRule::Puct));
    assert_eq!(settings.gumbel, Gumbel::default());
    let gumbel = Gumbel::default();
    assert_eq!(
        (gumbel.candidates, gumbel.c_visit, gumbel.c_scale, gumbel.noise),
        (16, 50.0, 1.0, true)
    );
    // A PUCT search has no target and no candidates.
    let mut s = search(&MINIMAX, 0, Settings::default(), &mut Zero, 1);
    assert!(target_of(&mut s).is_empty());
    assert!(s.candidates().is_empty());
}

#[test]
fn without_noise_the_hand_trace_on_minimax_comes_out_exactly() {
    // Two candidates from priors 0.2, 0.5 and 0.3 without noise: B and C. Four simulations, one phase
    // of two each. B's trips: B itself (0), then its first child by the interior rule (0.25): mean 0.125.
    // C's: C itself (0), then its first child (0.75): mean 0.375. σ(q) = 26 (q + 1) at two visits, so
    // C's 34.546 beats B's 28.557 (design-gumbel 5).
    let mut s =
        search(&MINIMAX, 0, gumbel(4, 2, false, InteriorRule::Gumbel), &mut root_hunches(), 1);
    assert_eq!([0, 1, 2].map(|option| s.visits(option)), [0, 2, 2]);
    assert_eq!(s.simulations(), 4);
    assert_eq!(s.nodes(), 5);
    assert_eq!(s.candidates(), [2]);
    assert_eq!(s.best(), Some(2));
    assert_eq!(s.child_value(1), Some(0.125));
    assert_eq!(s.child_value(2), Some(0.375));
    assert_eq!(s.value(), 0.375, "the finalist's value, not the root's mean of 0.25");
    assert_eq!(s.root(), Some(Root::Move(Player::First)));
    // The lesson: A completed at v_mix = (0 + 4 · (0.5 · 0.125 + 0.3 · 0.375) / 0.8) / 5 = 0.175, so
    // softmax(ln p + σ) = (0.00366, 0.00249, 0.99385).
    let target = target_of(&mut s);
    assert_eq!(target.len(), 3);
    for (t, e) in target.iter().zip([0.003_655_1, 0.002_490_3, 0.993_854_6]) {
        assert!(close(*t, e, 1e-6), "{target:?}");
    }
    assert!(close(target.iter().sum::<f64>(), 1.0, 1e-12));
    // The same, weighed: the scores are ln p + σ(completed), and the finalist is what the rule takes.
    let mut weighed: Vec<Weighed> = Vec::new();
    assert_eq!(s.weigh(0, &mut weighed), Some(2));
    assert_eq!(weighed.len(), 3);
    assert_eq!(weighed.iter().map(|w| w.visits).collect::<Vec<_>>(), [0, 2, 2]);
    assert_eq!(weighed[0].value, None);
    assert_eq!(weighed[1].value, Some(0.125));
    for (w, e) in weighed.iter().zip([28.940_562_1, 28.556_852_8, 34.546_027_2]) {
        assert!(close(w.score, e, 1e-6), "{:?}", w.score);
    }
    assert!(close(weighed[1].bonus, 29.25, 1e-9), "σ(0.125) at two visits");
}

#[test]
fn the_budget_is_spent_exactly_whatever_its_size() {
    for simulations in [0, 1, 2, 3, 5, 7, 16, 100, 101, 800] {
        for interior in [InteriorRule::Puct, InteriorRule::Gumbel] {
            let s = search(
                &MINIMAX,
                0,
                gumbel(simulations, 16, true, interior),
                &mut root_hunches(),
                3,
            );
            assert_eq!(s.simulations(), simulations, "{simulations} {interior:?}");
            let visits: u32 = [0, 1, 2].map(|option| s.visits(option)).iter().sum();
            assert_eq!(visits, simulations, "{simulations} {interior:?}");
            assert!(s.best().is_some(), "a finalist even at {simulations}");
        }
    }
}

#[test]
fn one_seed_gives_one_tree() {
    let report = |seed| {
        let mut s = search(
            &MINIMAX,
            0,
            gumbel(300, 3, true, InteriorRule::Gumbel),
            &mut root_hunches(),
            seed,
        );
        let target: Vec<u64> = target_of(&mut s).iter().map(|t| t.to_bits()).collect();
        ([0, 1, 2].map(|option| s.visits(option)), s.value().to_bits(), s.best(), s.nodes(), target)
    };
    assert_eq!(report(7), report(7));
    assert_eq!(report(8), report(8));
}

#[test]
fn where_no_option_is_better_the_lesson_is_the_prior() {
    // Whatever the draws choose to search, every completed value is 0, so the target is the prior.
    for seed in 1..=5 {
        let mut s =
            search(&FLAT, 0, gumbel(50, 3, true, InteriorRule::Gumbel), &mut root_hunches(), seed);
        let target = target_of(&mut s);
        for (t, p) in target.iter().zip([0.2, 0.5, 0.3]) {
            assert!(close(*t, p, 1e-12), "seed {seed}: {target:?}");
        }
        assert_eq!(s.simulations(), 50);
    }
}

#[test]
fn the_rules_still_solve_the_toys() {
    for interior in [InteriorRule::Puct, InteriorRule::Gumbel] {
        // MINIMAX: B, worth 0.25, against 90% of the prior on C.
        let mut on_c = Hunches(&[&[1.0, 1.0, 18.0]]);
        let mut s = search(&MINIMAX, 0, gumbel(3_000, 3, true, interior), &mut on_c, 1);
        assert_eq!(s.best(), Some(1), "{interior:?}");
        assert!(close(f64::from(s.value()), 0.25, 0.05), "{interior:?}: {}", s.value());
        let target = target_of(&mut s);
        assert!(target[1] > 0.9, "{interior:?}: {target:?}");
        // MOVE_THEN_JOINT: R, worth 0, against 80% on L; its children are joint picks, searched as before.
        let mut on_l = Hunches(&[&[8.0, 1.0, 1.0]]);
        let s = search(&MOVE_THEN_JOINT, 0, gumbel(10_000, 3, true, interior), &mut on_l, 1);
        assert_eq!(s.best(), Some(2), "{interior:?}");
        assert!(close(f64::from(s.value()), 0.0, 0.05), "{interior:?}: {}", s.value());
        // Nim with seven stones and equal priors: take 3.
        let seven = NimState { stones: 7, to_move: Player::First };
        let nim = Nim { take: 3 };
        let s = search(&nim, seven, gumbel(5_000, 3, true, interior), &mut Zero, 1);
        assert_eq!(s.best().and_then(|option| s.action(option)), Some(3), "{interior:?}");
        assert!(s.value() > 0.8, "{interior:?}: {}", s.value());
    }
}

#[test]
fn without_noise_the_candidates_are_the_most_likely() {
    // Priors 0.2, 0.5 and 0.3 with two candidates: A is never searched.
    let s =
        search(&MINIMAX, 0, gumbel(200, 2, false, InteriorRule::Gumbel), &mut root_hunches(), 1);
    assert_eq!(s.visits(0), 0);
    assert_eq!(s.visits(1) + s.visits(2), 200);
    // With one candidate, every simulation goes through B, the most likely, and it is the finalist.
    let s = search(&MINIMAX, 0, gumbel(50, 1, false, InteriorRule::Gumbel), &mut root_hunches(), 1);
    assert_eq!([0, 1, 2].map(|option| s.visits(option)), [0, 50, 0]);
    assert_eq!(s.best(), Some(1));
    assert_eq!(s.candidates(), [1]);
}

#[test]
fn a_pick_where_one_player_chooses_takes_the_gumbel_root_too() {
    // MOVE_THEN_JOINT's spot 2: only Second picks, 0.25 or −0.25, with weights 3 and 1. Without noise
    // both are candidates, and the finalist is the pick worth more to Second: −0.25, option 1.
    let mut hunches = Hunches(&[&[], &[], &[3.0, 1.0]]);
    let mut s =
        search(&MOVE_THEN_JOINT, 2, gumbel(20, 2, false, InteriorRule::Gumbel), &mut hunches, 1);
    assert_eq!(s.root(), Some(Root::Pick(Player::Second)));
    assert_eq!(s.visits(0) + s.visits(1), 20);
    assert_eq!(s.best(), Some(1));
    let target = target_of(&mut s);
    assert!(target[1] > target[0], "{target:?}");
}

#[test]
fn picks_where_both_choose_are_searched_as_before() {
    // PENNIES' root is a joint pick where both choose: the Gumbel rules do not apply there.
    let report = |settings| {
        let s = search(&PENNIES, 0, settings, &mut Zero, 1);
        ([0, 1, 2, 3].map(|option| s.visits(option)), s.value().to_bits(), s.best())
    };
    let puct =
        Settings { simulations: 2_000, first_play: FirstPlay::Fixed(0.0), ..Settings::default() };
    assert_eq!(report(gumbel(2_000, 16, true, InteriorRule::Gumbel)), report(puct));
}

#[test]
fn what_the_gumbel_rules_refuse() {
    let noise = Some(RootNoise { weight: 0.25, alpha: phalanx_search::Alpha::Fixed(0.3) });
    let mut s =
        Search::new(Settings { root_noise: noise, ..gumbel(10, 3, true, InteriorRule::Gumbel) });
    assert_eq!(
        s.run(&MINIMAX, &0, &mut root_hunches(), &mut SplitMix64::new(1)),
        Err(SearchError::Noise),
        "root noise under a Gumbel root"
    );
    let mut s = Search::new(Settings {
        first_play: FirstPlay::Untried,
        ..gumbel(10, 3, true, InteriorRule::Puct)
    });
    assert_eq!(
        s.run(&MINIMAX, &0, &mut Zero, &mut SplitMix64::new(1)),
        Err(SearchError::Rule),
        "a Gumbel root without a network's priors"
    );
    for bad in [
        Gumbel { candidates: 0, ..Gumbel::default() },
        Gumbel { c_scale: 0.0, ..Gumbel::default() },
        Gumbel { c_visit: f64::NAN, ..Gumbel::default() },
    ] {
        let mut s =
            Search::new(Settings { gumbel: bad, ..gumbel(10, 3, true, InteriorRule::Gumbel) });
        assert_eq!(
            s.run(&MINIMAX, &0, &mut root_hunches(), &mut SplitMix64::new(1)),
            Err(SearchError::Rule),
            "{bad:?}"
        );
        // The interior rule alone needs sound constants too.
        let inside = Settings {
            first_play: FirstPlay::Fixed(0.0),
            interior: InteriorRule::Gumbel,
            gumbel: bad,
            ..Settings::default()
        };
        let mut s = Search::new(inside);
        assert_eq!(
            s.run(&MINIMAX, &0, &mut root_hunches(), &mut SplitMix64::new(1)),
            Err(SearchError::Rule),
            "{bad:?} inside"
        );
    }
    // Diogenes' untried-first rule ignores the Gumbel constants, sound or not.
    let diogenes =
        Settings { gumbel: Gumbel { candidates: 0, ..Gumbel::default() }, ..Settings::default() };
    let mut s = Search::new(Settings { simulations: 10, ..diogenes });
    assert_eq!(s.run(&MINIMAX, &0, &mut Zero, &mut SplitMix64::new(1)), Ok(()));
}

#[test]
fn the_interior_rule_alone_keeps_the_root_as_puct() {
    // A PUCT root with the Gumbel rule below: the root's visits follow PUCT, so its most visited option
    // is the answer, there is no target, and below the root the weighed scores are the lagging gaps.
    let settings = Settings {
        simulations: 500,
        first_play: FirstPlay::Fixed(0.0),
        interior: InteriorRule::Gumbel,
        ..Settings::default()
    };
    let mut s = search(&MINIMAX, 0, settings, &mut root_hunches(), 1);
    assert_eq!(s.best(), Some(1));
    assert!(target_of(&mut s).is_empty());
    let b =
        s.children(0).find(|&child| s.vertex(child).is_some_and(|v| v.option == [1, 0])).unwrap();
    let mut weighed = Vec::new();
    let next = s.weigh(b, &mut weighed);
    assert_eq!(weighed.len(), 2);
    let total = f64::from(weighed.iter().map(|w| w.visits).sum::<u32>()) + 1.0;
    for w in &weighed {
        assert!(w.score <= 1.0 && w.score >= -f64::from(w.visits) / total, "{w:?}");
    }
    assert!(next.is_some_and(|option| option < 2));
}
