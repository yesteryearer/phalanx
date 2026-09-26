//! Shared test support.

pub mod rng;
pub mod strategies;

#[test]
fn splitmix64_matches_its_reference_outputs() {
    // Computed independently with Vigna's reference algorithm; design-m2-m3 A1 pins the same values.
    let first = |seed| {
        let mut r = rng::SplitMix64::new(seed);
        [r.next_u64(), r.next_u64(), r.next_u64()]
    };
    assert_eq!(
        first(0),
        [16_294_208_416_658_607_535, 7_960_286_522_194_355_700, 487_617_019_471_545_679]
    );
    assert_eq!(
        first(1_234_567),
        [6_457_827_717_110_365_317, 3_203_168_211_198_807_973, 9_817_491_932_198_370_423]
    );
}
