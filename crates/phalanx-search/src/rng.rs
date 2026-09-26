//! `SplitMix64` (Steele, Lea and Flood, 2014): the seeded generator of the search and of the computer
//! players (spec 7). The same seed gives the same numbers on every platform.

/// 2⁻⁵³, which scales a 53-bit integer into `[0, 1)`. A power of two, so the scaling is exact.
const UNIT: f64 = 1.0 / 9_007_199_254_740_992.0;

/// A `SplitMix64` generator. It is `Clone` but not `Copy`, so that a stream is never copied by accident.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitMix64(u64);

impl SplitMix64 {
    /// A generator seeded with `seed`.
    pub const fn new(seed: u64) -> SplitMix64 {
        SplitMix64(seed)
    }

    /// A generator that continues the stream whose state [`SplitMix64::state`] returned, as a saved game
    /// needs.
    pub const fn from_state(state: u64) -> SplitMix64 {
        SplitMix64(state)
    }

    /// The internal state, from which [`SplitMix64::from_state`] continues the stream.
    pub const fn state(&self) -> u64 {
        self.0
    }

    /// The next 64 random bits, with the constants of Vigna's reference implementation.
    pub const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `[0, 1)`: the top 53 bits of the next number, scaled.
    pub fn next_f64(&mut self) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "a 53-bit integer converts to f64 exactly")]
        let top = (self.next_u64() >> 11) as f64;
        top * UNIT
    }

    /// A number below `n`: the high word of the next number times `n`, which is unbiased to within 2⁻⁶⁴.
    /// It is 0 when `n` is 0.
    pub fn below(&mut self, n: u64) -> u64 {
        let wide = u128::from(self.next_u64()) * u128::from(n);
        // The high word of a product of two 64-bit numbers always fits 64 bits.
        u64::try_from(wide >> 64).unwrap_or(0)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "next_f64 is exact: a 53-bit integer times a power of two")]
mod tests {
    use super::SplitMix64;

    fn first<const N: usize>(seed: u64, draw: impl Fn(&mut SplitMix64) -> u64) -> [u64; N] {
        let mut r = SplitMix64::new(seed);
        core::array::from_fn(|_| draw(&mut r))
    }

    #[test]
    fn matches_the_reference_outputs() {
        // Computed independently with Vigna's reference algorithm; design-m2-m3 A1 pins the same values.
        assert_eq!(
            first::<3>(0, SplitMix64::next_u64),
            [16_294_208_416_658_607_535, 7_960_286_522_194_355_700, 487_617_019_471_545_679]
        );
        assert_eq!(
            first::<3>(1_234_567, SplitMix64::next_u64),
            [6_457_827_717_110_365_317, 3_203_168_211_198_807_973, 9_817_491_932_198_370_423]
        );
        assert_eq!(SplitMix64::new(12_345).next_f64(), 0.133_079_668_661_427_3);
    }

    #[test]
    fn numbers_below_a_bound() {
        assert_eq!(first::<3>(0, |r| r.below(6)), [5, 2, 0]);
        assert_eq!(first::<3>(0, |r| r.below(221)), [195, 95, 5]);
        assert_eq!(first::<8>(9, |r| r.below(1)), [0; 8]);
        assert_eq!(first::<2>(9, |r| r.below(0)), [0; 2]);
    }

    #[test]
    fn a_saved_state_continues_the_stream() {
        let mut r = SplitMix64::new(42);
        let _ = r.next_u64();
        let mut copy = SplitMix64::from_state(r.state());
        assert_eq!(copy, r);
        let [a, b] = [r.next_u64(), r.next_u64()];
        assert_eq!([copy.next_u64(), copy.next_u64()], [a, b]);
    }

    #[test]
    fn floats_lie_in_the_unit_interval() {
        let mut r = SplitMix64::new(7);
        for _ in 0..10_000 {
            let x = r.next_f64();
            assert!((0.0..1.0).contains(&x), "{x}");
        }
    }
}
