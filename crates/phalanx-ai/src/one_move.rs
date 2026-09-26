//! The one-move player (spec 7).

/// How many of the best actions the softmax chooses among (spec 7).
const TOP: usize = 8;

/// The softmax pick (spec 7), over scores given highest first. At temperature 0 it is the first.
/// Otherwise each of the first eight weighs `exp((v − v₀) / temperature)`, and the pick is the first
/// index at which `u` times the total weight, less the running weights, reaches 0; when rounding leaves
/// `u` past the last weight, the pick is the last of the eight. `exp` comes from `libm`, so the pick is
/// the same on every platform.
pub fn pick(scores: &[f64], u: f64, temperature: f64) -> usize {
    let top = &scores[..scores.len().min(TOP)];
    let (Some(&best), true) = (top.first(), temperature > 0.0) else { return 0 };
    let weight = |v: f64| libm::exp((v - best) / temperature);
    let total: f64 = top.iter().map(|&v| weight(v)).sum();
    let mut x = u * total;
    for (i, &v) in top.iter().enumerate() {
        x -= weight(v);
        if x <= 0.0 {
            return i;
        }
    }
    top.len() - 1
}

#[cfg(test)]
mod tests {
    use super::pick;

    #[test]
    fn softmax_over_the_top_eight() {
        // Weights 1, e^−1 and e^−2 at temperature 1.5.
        let scores = [3.0, 1.5, 0.0];
        assert_eq!([0.5, 0.7, 0.95].map(|u| pick(&scores, u, 1.5)), [0, 1, 2]);
        assert_eq!(pick(&[1.0; 10], 0.999, 1.5), 7, "only the first eight are weighed");
        assert_eq!(pick(&scores, 0.99, 0.0), 0, "temperature 0 takes the best");
        assert_eq!(pick(&[], 0.5, 1.5), 0);
    }
}
