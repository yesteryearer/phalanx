//! Proptest strategies for the integration tests.

use phalanx_core::{KindStats, Params};
use proptest::prelude::*;

/// Any valid ruleset parameters, across every range spec 4 allows.
pub fn arb_params() -> impl Strategy<Value = Params> {
    (2u8..=8)
        .prop_flat_map(|radius| (Just(radius), 1..=radius))
        .prop_flat_map(|(radius, start_row)| {
            let row_len = 2 * radius - start_row + 1;
            let stats = (1u8..=9, 0u8..=8, 1u8..=20);
            (Just((radius, start_row)), 1..=row_len, stats, 0u8..=3, 1u8..=20, 1u8..=200)
        })
        .prop_map(
            |(
                (radius, start_row),
                pieces_per_side,
                (attack, armor, max_health),
                wall,
                points,
                rounds,
            )| {
                Params {
                    radius,
                    pieces_per_side,
                    start_row,
                    hoplite: KindStats { attack, armor, max_health },
                    wall_bonus: wall,
                    points_to_win: points,
                    round_limit: rounds,
                }
            },
        )
}
