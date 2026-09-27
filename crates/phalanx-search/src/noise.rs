//! Root noise (spec 6.10, design-achilles-v0.1 2): Dirichlet noise mixed into a guided search's priors at
//! its root, so that self-play also tries options the network does not yet favour (AlphaGo Zero,
//! AlphaZero, KataGo).
//!
//! Every draw comes from the search's [`SplitMix64`]: Gamma draws by Marsaglia and Tsang's method (2000),
//! from normal draws by Box and Muller's. They use the platform's `ln`, `cos` and `exp`, as the search's
//! exploration term uses its `ln`, so the same seed gives the same noise on one platform, and noise equal
//! to the last bit or so across platforms.

use core::f64::consts::TAU;

use crate::rng::SplitMix64;

/// Dirichlet noise for the priors at a guided search's root (spec 6.10): each prior p becomes
/// `(1 − weight) · p + weight · η`, where η is drawn from the symmetric Dirichlet distribution of the
/// root's concentration over its options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RootNoise {
    /// The noise's share of each prior, from 0 to 1: 0.25 in AlphaGo Zero, AlphaZero and KataGo.
    pub weight: f64,
    /// The concentration of the Dirichlet distribution the noise is drawn from.
    pub alpha: Alpha,
}

/// The concentration of root noise, which must come out finite and above 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alpha {
    /// The same at every root: AlphaZero's 0.3 for chess, 0.15 for shogi and 0.03 for Go.
    Fixed(f64),
    /// This total shared evenly among the root's options: KataGo's 0.03 · 19² ≈ 10.83 gives each of the
    /// start's 221 moves 0.049.
    PerOption(f64),
}

impl RootNoise {
    /// The concentration at a root with `options` options: `None` unless the weight lies from 0 to 1 and
    /// the concentration is finite and above 0.
    pub fn concentration(&self, options: usize) -> Option<f64> {
        #[expect(clippy::cast_precision_loss, reason = "a count of options is far below 2⁵³")]
        let count = options.max(1) as f64;
        let alpha = match self.alpha {
            Alpha::Fixed(alpha) => alpha,
            Alpha::PerOption(total) => total / count,
        };
        let valid = (0.0..=1.0).contains(&self.weight) && alpha.is_finite() && alpha > 0.0;
        valid.then_some(alpha)
    }

    /// Mixes the noise into `priors` in place, drawing η with `rng` into `scratch`: each prior p becomes
    /// `(1 − weight) · p + weight · η`. `None`, with the priors and the generator untouched, where
    /// [`concentration`](RootNoise::concentration) is `None`.
    pub fn mix(
        &self,
        priors: &mut [f64],
        rng: &mut SplitMix64,
        scratch: &mut Vec<f64>,
    ) -> Option<()> {
        let alpha = self.concentration(priors.len())?;
        dirichlet(alpha, priors.len(), rng, scratch);
        for (prior, eta) in priors.iter_mut().zip(scratch.iter()) {
            *prior = (1.0 - self.weight) * *prior + self.weight * eta;
        }
        Some(())
    }
}

/// Writes a draw from the symmetric Dirichlet distribution of concentration `alpha` over `n` options into
/// `out`, after clearing it: weights of 0 or more that sum to 1. `alpha` must be finite and above 0.
///
/// Each weight is a Gamma(`alpha`) draw divided by their total, the options drawn in order. The draws
/// are taken as logarithms and scaled by the largest before they leave them, so a small `alpha`, whose
/// draws may lie far below the smallest float, still gives weights that sum to 1. No options draw
/// nothing.
pub fn dirichlet(alpha: f64, n: usize, rng: &mut SplitMix64, out: &mut Vec<f64>) {
    out.clear();
    out.extend((0..n).map(|_| log_gamma(alpha, rng)));
    let top = out.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut total = 0.0;
    for w in out.iter_mut() {
        *w = (*w - top).exp();
        total += *w;
    }
    for w in out.iter_mut() {
        *w /= total;
    }
}

/// A number in `(0, 1]`, whose logarithm is finite.
fn unit(rng: &mut SplitMix64) -> f64 {
    1.0 - rng.next_f64()
}

/// A standard normal draw (Box and Muller, 1958), from two numbers: `√(−2 ln u₁) · cos(2π u₂)`, with u₁
/// in `(0, 1]`.
fn normal(rng: &mut SplitMix64) -> f64 {
    let radius = (-2.0 * unit(rng).ln()).sqrt();
    radius * (TAU * rng.next_f64()).cos()
}

/// The logarithm of a draw from the Gamma distribution of shape `alpha`, above 0, and scale 1.
///
/// From shape 1 up it is Marsaglia and Tsang's method: with d = `alpha` − ⅓ and c = 1 / √(9d), draw a
/// normal z until 1 + cz > 0, set v = (1 + cz)³ and draw u; accept d·v when u < 1 − 0.0331 z⁴, or else
/// when ln u < z²/2 + d(1 − v + ln v), and otherwise start again. Below shape 1 it draws Gamma(`alpha` +
/// 1) and then u, and multiplies by u^(1/`alpha`): it adds ln(u) / `alpha` to the logarithm.
fn log_gamma(alpha: f64, rng: &mut SplitMix64) -> f64 {
    if alpha < 1.0 {
        let lifted = log_gamma(alpha + 1.0, rng);
        return lifted + unit(rng).ln() / alpha;
    }
    let shape = alpha - 1.0 / 3.0;
    let spread = 1.0 / (9.0 * shape).sqrt();
    loop {
        let (z, cube) = loop {
            let z = normal(rng);
            let v = 1.0 + spread * z;
            if v > 0.0 {
                break (z, v * v * v);
            }
        };
        let u = unit(rng);
        let square = z * z;
        let squeeze = u < 1.0 - 0.0331 * square * square;
        if squeeze || u.ln() < 0.5 * square + shape * (1.0 - cube + cube.ln()) {
            return (shape * cube).ln();
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "mixes are compared bit for bit with the formula's own arithmetic"
)]
mod tests {
    use super::{Alpha, RootNoise, dirichlet, log_gamma, normal};
    use crate::rng::SplitMix64;

    fn near(got: f64, want: f64, tolerance: f64) -> bool {
        (got - want).abs() <= tolerance
    }

    /// `seed`'s generator after `draws` draws.
    fn after(seed: u64, draws: usize) -> SplitMix64 {
        let mut rng = SplitMix64::new(seed);
        for _ in 0..draws {
            let _ = rng.next_u64();
        }
        rng
    }

    /// The mean and the sample variance of `n` draws.
    fn moments(n: usize, mut draw: impl FnMut() -> f64) -> (f64, f64) {
        let values: Vec<f64> = (0..n).map(|_| draw()).collect();
        #[expect(clippy::cast_precision_loss, reason = "a count of draws is far below 2⁵³")]
        let count = n as f64;
        let mean = values.iter().sum::<f64>() / count;
        let variance = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (count - 1.0);
        (mean, variance)
    }

    #[test]
    fn the_first_normal_draws() {
        // Worked out independently from SplitMix64's definition and Box and Muller's formula (the
        // scratch script noise/ref.py): two numbers a draw.
        let mut rng = SplitMix64::new(1);
        let draws = [normal(&mut rng), normal(&mut rng), normal(&mut rng)];
        for (got, want) in draws.into_iter().zip([
            -0.034_267_321_791_851_144,
            -2.500_067_493_369_867_7,
            0.087_722_468_314_886_35,
        ]) {
            assert!(near(got, want, 1e-12), "{got} against {want}");
        }
        assert_eq!(rng, after(1, 6));
    }

    #[test]
    fn the_first_gamma_draws() {
        // Seed 7's first normal, 0.98847…, passes at once with u = 0.09924…: three numbers. Below shape
        // 1, the lifted draw's three and one more for u^(1/α).
        for (alpha, want, draws) in [
            (2.5, 1.379_183_389_757_294_3, 3),
            (1.0, 0.611_534_060_689_331_2, 3),
            (0.3, -2.081_834_983_297_434_8, 4),
        ] {
            let mut rng = SplitMix64::new(7);
            let got = log_gamma(alpha, &mut rng);
            assert!(near(got, want, 1e-12), "shape {alpha}: {got} against {want}");
            assert_eq!(rng, after(7, draws), "shape {alpha}");
        }
    }

    #[test]
    fn normal_draws_have_mean_0_and_variance_1() {
        // 20,000 draws: the standard error is 0.007 on the mean and 0.01 on the variance.
        let mut rng = SplitMix64::new(3);
        let (mean, variance) = moments(20_000, || normal(&mut rng));
        assert!(near(mean, 0.0, 0.035), "{mean}");
        assert!(near(variance, 1.0, 0.05), "{variance}");
    }

    #[test]
    fn gamma_draws_have_mean_and_variance_alpha() {
        // Gamma(α) has mean α and variance α. With 20,000 draws, each tolerance is 5 standard errors:
        // √(α / n) on the mean, and about √((2α² + 6α) / n) on the variance.
        for (seed, alpha) in [(1, 0.049), (2, 0.3), (3, 1.0), (4, 2.5), (5, 7.0)] {
            let mut rng = SplitMix64::new(seed);
            let (mean, variance) = moments(20_000, || log_gamma(alpha, &mut rng).exp());
            let n = 20_000.0;
            assert!(near(mean, alpha, 5.0 * (alpha / n).sqrt()), "shape {alpha}: mean {mean}");
            let spread = 5.0 * ((2.0 * alpha * alpha + 6.0 * alpha) / n).sqrt();
            assert!(near(variance, alpha, spread), "shape {alpha}: variance {variance}");
        }
    }

    #[test]
    fn a_draw_is_repeated_by_its_seed() {
        let draw = |seed| {
            let mut out = Vec::new();
            dirichlet(0.3, 5, &mut SplitMix64::new(seed), &mut out);
            out.iter().map(|w| w.to_bits()).collect::<Vec<u64>>()
        };
        assert_eq!(draw(9), draw(9));
        assert_ne!(draw(9), draw(10));
    }

    #[test]
    fn the_concentration_at_a_root() {
        let noise = |weight, alpha| RootNoise { weight, alpha };
        assert_eq!(noise(0.25, Alpha::Fixed(0.3)).concentration(221), Some(0.3));
        assert_eq!(noise(0.25, Alpha::PerOption(10.83)).concentration(221), Some(10.83 / 221.0));
        assert_eq!(noise(0.25, Alpha::PerOption(3.0)).concentration(2), Some(1.5));
        assert_eq!(noise(0.25, Alpha::PerOption(3.0)).concentration(0), Some(3.0), "as one option");
        assert_eq!(noise(0.0, Alpha::Fixed(0.3)).concentration(3), Some(0.3), "no weight");
        assert_eq!(noise(1.0, Alpha::Fixed(0.3)).concentration(3), Some(0.3), "all noise");
        for bad in [
            noise(1.5, Alpha::Fixed(0.3)),
            noise(-0.1, Alpha::Fixed(0.3)),
            noise(f64::NAN, Alpha::Fixed(0.3)),
            noise(0.25, Alpha::Fixed(0.0)),
            noise(0.25, Alpha::Fixed(-1.0)),
            noise(0.25, Alpha::Fixed(f64::NAN)),
            noise(0.25, Alpha::Fixed(f64::INFINITY)),
            noise(0.25, Alpha::PerOption(0.0)),
            noise(0.25, Alpha::PerOption(f64::INFINITY)),
        ] {
            assert_eq!(bad.concentration(3), None, "{bad:?}");
        }
    }

    #[test]
    fn mixing_blends_the_draw_into_the_priors() {
        // Seed 1's draw over 3 options at 0.3 is 0.4781, 0.3249 and 0.1970 (noise/ref.py), twelve
        // numbers in all; at weight ¼ the priors 0.2, 0.5 and 0.3 become 0.2695, 0.4562 and 0.2743.
        let noise = RootNoise { weight: 0.25, alpha: Alpha::Fixed(0.3) };
        let mut priors = [0.2, 0.5, 0.3];
        let mut rng = SplitMix64::new(1);
        let mut scratch = Vec::new();
        assert_eq!(noise.mix(&mut priors, &mut rng, &mut scratch), Some(()));
        for (got, want) in priors.into_iter().zip([
            0.269_518_399_528_166_36,
            0.456_230_761_493_005_3,
            0.274_250_838_978_828_3,
        ]) {
            assert!(near(got, want, 1e-12), "{got} against {want}");
        }
        assert_eq!(rng, after(1, 12));
        // The mix is the formula over that very draw, bit for bit.
        let mut eta = Vec::new();
        dirichlet(0.3, 3, &mut SplitMix64::new(1), &mut eta);
        let expected: Vec<f64> =
            [0.2, 0.5, 0.3].iter().zip(&eta).map(|(p, e)| (1.0 - 0.25) * p + 0.25 * e).collect();
        assert_eq!(priors.to_vec(), expected);
    }

    #[test]
    fn noise_that_is_not_noise_leaves_everything_as_it_was() {
        let noise = RootNoise { weight: 2.0, alpha: Alpha::Fixed(0.3) };
        let mut priors = [0.2, 0.5, 0.3];
        let mut rng = SplitMix64::new(1);
        assert_eq!(noise.mix(&mut priors, &mut rng, &mut Vec::new()), None);
        assert_eq!(priors, [0.2, 0.5, 0.3]);
        assert_eq!(rng, SplitMix64::new(1), "nothing was drawn");
    }

    #[test]
    fn all_noise_and_no_noise() {
        let mut scratch = Vec::new();
        let mut eta = Vec::new();
        dirichlet(0.3, 3, &mut SplitMix64::new(4), &mut eta);
        // At weight 1 the priors become the draw exactly: 0 · p + η.
        let mut priors = [0.2, 0.5, 0.3];
        let all = RootNoise { weight: 1.0, alpha: Alpha::Fixed(0.3) };
        assert_eq!(all.mix(&mut priors, &mut SplitMix64::new(4), &mut scratch), Some(()));
        assert_eq!(priors.to_vec(), eta);
        // At weight 0 they stay as they were, though the draw is still made.
        let mut priors = [0.2, 0.5, 0.3];
        let none = RootNoise { weight: 0.0, alpha: Alpha::Fixed(0.3) };
        let mut rng = SplitMix64::new(4);
        assert_eq!(none.mix(&mut priors, &mut rng, &mut scratch), Some(()));
        assert_eq!(priors, [0.2, 0.5, 0.3]);
        assert_ne!(rng, SplitMix64::new(4));
    }
}
