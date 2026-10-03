//! Gumbel search (design-gumbel 1), after Danihelka, Guez, Schrittwieser and Silver, "Policy improvement
//! by planning with Gumbel" (2022). The root samples a few candidates without replacement from the
//! network's prior, by adding Gumbel noise to the log-priors and keeping the top k; spends its budget on
//! them by sequential halving; and plays the finalist. The lesson it leaves is the improved policy
//! `softmax(log-prior + σ(completed Q))`, which equals the prior wherever the values do not differ, so a
//! side whose every option looks equally lost keeps its policy instead of learning the noise. Below the
//! root, a deterministic rule visits the option whose share of the visits lags its improved policy most.
//!
//! This module holds the rules' constants and the arithmetic, each piece checked by hand in its tests.

/// The constants of the Gumbel rules (design-gumbel M3), every one a knob.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gumbel {
    /// Candidates sampled at the root, 1 or more: 16 in the paper.
    pub candidates: u32,
    /// σ's visit term, 0 or more: 50 in the paper.
    pub c_visit: f64,
    /// σ's scale, above 0: 1 in the paper.
    pub c_scale: f64,
    /// Whether the root adds Gumbel noise to the log-priors, so that the candidates are a sample and the
    /// finalist varies (self-play), or takes the most likely options and is deterministic (evaluation).
    pub noise: bool,
}

impl Default for Gumbel {
    /// [`Gumbel::PAPER`].
    fn default() -> Gumbel {
        Gumbel::PAPER
    }
}

impl Gumbel {
    /// The paper's constants, with noise: 16 candidates, `c_visit` 50, `c_scale` 1.
    pub const PAPER: Gumbel = Gumbel { candidates: 16, c_visit: 50.0, c_scale: 1.0, noise: true };

    /// Whether the constants are constants: at least one candidate, a finite `c_visit` of 0 or more, and a
    /// finite `c_scale` above 0.
    pub fn is_valid(&self) -> bool {
        self.candidates >= 1
            && self.c_visit.is_finite()
            && self.c_visit >= 0.0
            && self.c_scale.is_finite()
            && self.c_scale > 0.0
    }

    /// σ(q) for a value `q` to the chooser between −1 and 1 (design-gumbel 1.4), the paper's
    /// transformation on the value mapped to 0..1: `(c_visit + max_visits) · c_scale · (q + 1) / 2`. It
    /// grows with the most visits any option got, so a gap between well-visited options counts for more.
    pub fn sigma(&self, max_visits: u32, q: f64) -> f64 {
        (self.c_visit + f64::from(max_visits)) * self.c_scale * (q + 1.0) / 2.0
    }
}

/// How the root chooses (design-gumbel 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootRule {
    /// PUCT over every option, with the root noise if any: Diogenes' rule and the first runs'.
    Puct,
    /// Gumbel-top-k candidates and sequential halving (design-gumbel 1.1 to 1.3). It needs a network's
    /// priors, and takes no root noise.
    Gumbel,
}

/// How the vertices below the root choose (design-gumbel 1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteriorRule {
    /// PUCT.
    Puct,
    /// The option whose share of the visits lags its improved policy most: `argmax π′(a) − N(a) / (1 +
    /// ΣN)`, with no draw and no exploration constant.
    Gumbel,
}

/// 2⁻⁵³, the smallest number above 0 that [`SplitMix64::next_f64`](crate::SplitMix64::next_f64) gives,
/// which clamps a draw of exactly 0.
const UNIT: f64 = 1.0 / 9_007_199_254_740_992.0;

/// The least a prior counts as when its logarithm is taken: the network's priors are a softmax, so none
/// is 0, but a floor keeps the logits finite whatever an evaluator gives.
pub const FLOOR: f64 = 1e-12;

/// A Gumbel(0, 1) draw from a uniform draw `u` in 0..1 (design-gumbel 1.1): `−ln(−ln u)`, with a `u` of
/// 0 clamped to the smallest positive draw, so that the result is always finite.
pub fn gumbel(u: f64) -> f64 {
    -(-u.max(UNIT).ln()).ln()
}

/// The indices of the `k` largest of `scores`, largest first, the lower index first among equals; every
/// index, in that order, when `k` is not below their number.
pub fn top_k(scores: &[f64], k: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
    order.truncate(k);
    order
}

/// Sequential halving's plan for `simulations` over `candidates` (design-gumbel 1.2): for each phase, how
/// many candidates are still in and how many simulations each gets. Each phase divides the budget left by
/// the phases left and the candidates in, never giving fewer than one while the budget lasts, and the last
/// phase takes whatever is left, so that `Σ in · each ≤ simulations` with at most `in − 1` left over,
/// which the search gives the finalist. After each phase the better half stays, rounded up. With one
/// candidate there is one phase with everything.
pub fn halving_plan(simulations: u32, candidates: usize) -> Vec<(usize, u32)> {
    let m = candidates.max(1);
    if m == 1 {
        return vec![(1, simulations)];
    }
    // ⌈log₂ m⌉ for m ≥ 2: the bits of m − 1.
    let phases = usize::try_from((m - 1).ilog2() + 1).unwrap_or(1);
    let mut plan = Vec::with_capacity(phases);
    let mut left = simulations;
    let mut remaining = m;
    for phase in 0..phases {
        let count = u32::try_from(remaining).unwrap_or(u32::MAX).max(1);
        let cap = left / count;
        let each = if phase + 1 == phases {
            cap
        } else {
            let phases_left = u32::try_from(phases - phase).unwrap_or(1);
            let share = left / count.saturating_mul(phases_left);
            if left == 0 { 0 } else { share.max(1).min(cap) }
        };
        plan.push((remaining, each));
        left -= each * count;
        remaining = remaining.div_ceil(2);
    }
    plan
}

/// Scales `scores` into a distribution in place: `exp(s − max) / Σ`. Scores that are all −∞ or not
/// numbers become an even distribution; an empty slice stays empty.
pub fn softmax_in_place(scores: &mut [f64]) {
    let top = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if scores.is_empty() {
        return;
    }
    if !top.is_finite() {
        #[expect(clippy::cast_precision_loss, reason = "a count of options is far below 2⁵³")]
        let even = 1.0 / scores.len() as f64;
        scores.fill(even);
        return;
    }
    let mut total = 0.0;
    for s in scores.iter_mut() {
        *s = (*s - top).exp();
        total += *s;
    }
    for s in scores.iter_mut() {
        *s /= total;
    }
}

/// The improved policy (design-gumbel 1.4): `softmax(logits + σ(completed))` under `g`, with `max_visits`
/// the most visits any option got, written into `out` after clearing it. `logits` and `completed` run
/// option by option. With every completed value alike, it is the prior itself.
pub fn improved(
    logits: &[f64],
    completed: &[f64],
    g: &Gumbel,
    max_visits: u32,
    out: &mut Vec<f64>,
) {
    out.clear();
    out.extend(logits.iter().zip(completed).map(|(&l, &q)| l + g.sigma(max_visits, q)));
    softmax_in_place(out);
}

/// The completed value of the options not yet visited (design-gumbel M4): the network's own value of the
/// position, `net_value`, mixed with the visited options' values weighted by their priors, in the
/// proportion of the visits in all: `(net_value + ΣN · Σ p(a) q(a) / Σ p(a)) / (1 + ΣN)` over the visited
/// options `a`. The network's value alone when nothing has been visited. All values are to the chooser.
pub fn v_mix(net_value: f64, priors: &[f64], values: &[Option<f64>], visits: &[u32]) -> f64 {
    let total: u32 = visits.iter().sum();
    let (mut weight, mut weighted) = (0.0, 0.0);
    for ((p, value), n) in priors.iter().zip(values).zip(visits) {
        if let Some(q) = value
            && *n > 0
        {
            weight += p;
            weighted += p * q;
        }
    }
    if total == 0 || weight <= 0.0 {
        return net_value;
    }
    (net_value + f64::from(total) * (weighted / weight)) / (1.0 + f64::from(total))
}

/// The interior rule's option (design-gumbel 1.5): the one whose share of the visits lags its improved
/// policy most, `argmax π′(a) − N(a) / (1 + ΣN)`, the lowest among equals; 0 with no options.
pub fn lagging(improved: &[f64], visits: &[u32]) -> usize {
    let total = f64::from(visits.iter().sum::<u32>()) + 1.0;
    let mut best = (0, f64::NEG_INFINITY);
    for (i, (&p, &n)) in improved.iter().zip(visits).enumerate() {
        let gap = p - f64::from(n) / total;
        if gap > best.1 {
            best = (i, gap);
        }
    }
    best.0
}

#[cfg(test)]
mod tests {
    use super::{
        FLOOR, Gumbel, gumbel, halving_plan, improved, lagging, softmax_in_place, top_k, v_mix,
    };
    use crate::rng::SplitMix64;

    fn close(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    #[test]
    fn the_paper_s_constants_are_the_default_and_are_constants() {
        let g = Gumbel::default();
        assert_eq!((g.candidates, g.c_visit, g.c_scale, g.noise), (16, 50.0, 1.0, true));
        assert!(g.is_valid());
        for bad in [
            Gumbel { candidates: 0, ..g },
            Gumbel { c_visit: -1.0, ..g },
            Gumbel { c_visit: f64::NAN, ..g },
            Gumbel { c_scale: 0.0, ..g },
            Gumbel { c_scale: f64::INFINITY, ..g },
        ] {
            assert!(!bad.is_valid(), "{bad:?}");
        }
        assert!(Gumbel { c_visit: 0.0, noise: false, ..g }.is_valid());
    }

    #[test]
    fn sigma_maps_the_value_to_the_unit_interval_and_scales_it_by_the_visits() {
        let g = Gumbel::default();
        // (50 + 10) · 1 · (0.4 + 1) / 2 and (50 + 10) · 1 · (0.2 + 1) / 2 (design-gumbel 1.4).
        assert!(close(g.sigma(10, 0.4), 42.0, 1e-12));
        assert!(close(g.sigma(10, 0.2), 36.0, 1e-12));
        assert!(close(g.sigma(0, -1.0), 0.0, 1e-12), "a sure loss adds nothing");
        assert!(close(g.sigma(0, 1.0), 50.0, 1e-12), "a sure win adds c_visit at no visits");
        let half = Gumbel { c_scale: 0.5, ..g };
        assert!(close(half.sigma(10, 0.4), 21.0, 1e-12));
    }

    #[test]
    fn gumbel_draws_from_known_uniforms() {
        // −ln(−ln u): 0 at u = e⁻¹, −1 at u = e⁻ᵉ, 1 at u = e^(−1/e).
        assert!(close(gumbel((-1.0_f64).exp()), 0.0, 1e-12));
        assert!(close(gumbel((-core::f64::consts::E).exp()), -1.0, 1e-12));
        assert!(close(gumbel((-1.0 / core::f64::consts::E).exp()), 1.0, 1e-12));
        // A draw of exactly 0 is clamped to 2⁻⁵³, so the result is finite: about −3.6038.
        assert!(close(gumbel(0.0), -3.603_778_992_970_457_6, 1e-12));
        assert!(gumbel(1.0 - 1.0 / 9_007_199_254_740_992.0).is_finite());
        // Draws from the generator are finite and, over many, spread as Gumbel(0, 1): mean ≈ γ ≈ 0.5772.
        let mut rng = SplitMix64::new(3);
        let n = 20_000;
        let mut sum = 0.0;
        for _ in 0..n {
            let g = gumbel(rng.next_f64());
            assert!(g.is_finite());
            sum += g;
        }
        let mean = sum / f64::from(n);
        assert!(close(mean, 0.577_2, 0.03), "{mean}");
    }

    #[test]
    fn top_k_keeps_the_largest_in_order_with_the_lower_index_among_equals() {
        assert_eq!(top_k(&[0.1, 0.7, 0.3, 0.7], 2), [1, 3]);
        assert_eq!(top_k(&[0.1, 0.7, 0.3, 0.7], 3), [1, 3, 2]);
        assert_eq!(top_k(&[0.1, 0.7, 0.3], 10), [1, 2, 0], "every index when k is not below");
        assert_eq!(top_k(&[], 3), Vec::<usize>::new());
        assert_eq!(top_k(&[f64::NAN, 1.0], 1), [0], "a NaN sorts above every number");
    }

    #[test]
    fn halving_plans_spend_the_budget_in_halving_phases() {
        // 800 over 16: four phases; 192, 200, 204 and 204 simulations (design-gumbel 1.2).
        assert_eq!(halving_plan(800, 16), [(16, 12), (8, 25), (4, 51), (2, 102)]);
        // 100 over 16: 16, 24, 28 and 32.
        assert_eq!(halving_plan(100, 16), [(16, 1), (8, 3), (4, 7), (2, 16)]);
        // 101 over 16 leaves one, which the finalist gets.
        assert_eq!(halving_plan(101, 16), [(16, 1), (8, 3), (4, 7), (2, 16)]);
        // Three candidates and three simulations: each once, then the two best are halved unvisited.
        assert_eq!(halving_plan(3, 3), [(3, 1), (2, 0)]);
        assert_eq!(halving_plan(4, 2), [(2, 2)]);
        assert_eq!(halving_plan(7, 5), [(5, 1), (3, 0), (2, 1)]);
        assert_eq!(halving_plan(0, 3), [(3, 0), (2, 0)]);
        assert_eq!(halving_plan(5, 1), [(1, 5)]);
        assert_eq!(halving_plan(5, 0), [(1, 5)], "no candidates plan as one");
        for (n, m) in [(800, 16), (100, 16), (101, 16), (3, 3), (7, 5), (1_000, 7), (9, 9)] {
            let plan = halving_plan(n, m);
            let spent: u32 = plan.iter().map(|&(k, each)| u32::try_from(k).unwrap() * each).sum();
            assert!(spent <= n && n - spent < u32::try_from(m).unwrap(), "{n} over {m}: {plan:?}");
            assert_eq!(plan.last().map(|&(k, _)| k.div_ceil(2)), Some(1), "{plan:?} ends at one");
        }
    }

    #[test]
    fn softmax_is_a_distribution_and_shrugs_at_nothing() {
        let mut scores = vec![1.0, 2.0, 3.0];
        softmax_in_place(&mut scores);
        let expected = [0.090_030_573_170_380_46, 0.244_728_471_054_797_6, 0.665_240_955_774_821_9];
        for (s, e) in scores.iter().zip(expected) {
            assert!(close(*s, e, 1e-12));
        }
        let mut shifted = vec![1_001.0, 1_002.0, 1_003.0];
        softmax_in_place(&mut shifted);
        for (s, e) in shifted.iter().zip(expected) {
            assert!(close(*s, e, 1e-12), "a shift changes nothing");
        }
        let mut infinite = vec![f64::NEG_INFINITY, f64::NEG_INFINITY];
        softmax_in_place(&mut infinite);
        assert_eq!(infinite, [0.5, 0.5]);
        let mut empty: Vec<f64> = Vec::new();
        softmax_in_place(&mut empty);
        assert!(empty.is_empty());
    }

    #[test]
    fn the_improved_policy_is_the_prior_where_the_values_do_not_differ() {
        // The worked example of design-gumbel 1.4: priors ½, 0.3 and 0.2, ten visits at most.
        let g = Gumbel::default();
        let priors = [0.5, 0.3, 0.2];
        let logits: Vec<f64> = priors.iter().map(|p: &f64| p.ln()).collect();
        let mut out = Vec::new();
        improved(&logits, &[0.2, 0.2, 0.2], &g, 10, &mut out);
        for (pi, p) in out.iter().zip(priors) {
            assert!(close(*pi, p, 1e-12), "{out:?}");
        }
        // Values 0.4, 0.2 and 0.2: σ adds 42, 36 and 36, and the first option takes nearly all.
        improved(&logits, &[0.4, 0.2, 0.2], &g, 10, &mut out);
        for (pi, e) in out.iter().zip([0.997_527, 0.001_484, 0.000_989]) {
            assert!(close(*pi, e, 1e-6), "{out:?}");
        }
        assert!(close(out.iter().sum::<f64>(), 1.0, 1e-12));
    }

    #[test]
    fn the_improved_policy_never_lowers_the_expected_value() {
        // For any monotone σ, Σ π′(a) q(a) ≥ Σ p(a) q(a): reweighting by an increasing function of q
        // cannot lower the mean. Checked on seeded random cases of 2 to 12 options.
        let g = Gumbel::default();
        let mut rng = SplitMix64::new(11);
        let mut out = Vec::new();
        for case in 0..2_000 {
            let n = 2 + usize::try_from(rng.below(11)).unwrap();
            let mut priors: Vec<f64> = (0..n).map(|_| rng.next_f64() + 1e-3).collect();
            let total: f64 = priors.iter().sum();
            for p in &mut priors {
                *p /= total;
            }
            let logits: Vec<f64> = priors.iter().map(|p| p.ln()).collect();
            let values: Vec<f64> = (0..n).map(|_| 2.0 * rng.next_f64() - 1.0).collect();
            let max_visits = u32::try_from(rng.below(1_000)).unwrap();
            improved(&logits, &values, &g, max_visits, &mut out);
            let before: f64 = priors.iter().zip(&values).map(|(p, q)| p * q).sum();
            let after: f64 = out.iter().zip(&values).map(|(p, q)| p * q).sum();
            assert!(after >= before - 1e-12, "case {case}: {before} > {after}");
        }
    }

    #[test]
    fn the_mixed_value_fills_in_for_the_unvisited() {
        // v̂ 0.1; priors ½, 0.3, 0.2; the first visited 3 times at 0.4 and the second once at 0.2:
        // (0.1 + 4 · (0.5 · 0.4 + 0.3 · 0.2) / 0.8) / 5 = 0.28 (design-gumbel M4).
        let mixed = v_mix(0.1, &[0.5, 0.3, 0.2], &[Some(0.4), Some(0.2), None], &[3, 1, 0]);
        assert!(close(mixed, 0.28, 1e-12), "{mixed}");
        assert!(
            close(v_mix(0.1, &[0.5, 0.5], &[None, None], &[0, 0]), 0.1, 1e-12),
            "nothing visited"
        );
        // A visited option with no value counts for nothing.
        assert!(close(v_mix(0.3, &[0.5, 0.5], &[None, Some(0.9)], &[2, 0]), 0.3, 1e-12));
    }

    #[test]
    fn the_lagging_option_is_the_one_furthest_behind_its_share() {
        // π′ ½, 0.3, 0.2 with visits 3, 1, 0: the gaps are −0.1, 0.1 and 0.2.
        assert_eq!(lagging(&[0.5, 0.3, 0.2], &[3, 1, 0]), 2);
        assert_eq!(lagging(&[0.5, 0.5], &[0, 0]), 0, "the lowest among equals");
        assert_eq!(lagging(&[0.5, 0.5], &[1, 0]), 1);
        assert_eq!(lagging(&[], &[]), 0);
    }

    #[test]
    fn the_prior_floor_keeps_logits_finite() {
        assert!(FLOOR.max(0.0).ln().is_finite());
    }
}
