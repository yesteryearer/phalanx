//! Proptest strategies for the integration tests.

use phalanx_core::{KindStats, Params, SupportRule, TallyRule};
use proptest::prelude::*;

/// Any valid ruleset parameters, across every range spec 4 allows, under either support rule and either
/// tally.
pub fn arb_params() -> impl Strategy<Value = Params> {
    (2u8..=8)
        .prop_flat_map(|radius| (Just(radius), 1..=radius))
        .prop_flat_map(|(radius, start_row)| {
            let rows: u8 = (start_row..=radius).map(|d| 2 * radius - d + 1).sum();
            let stats = (1u8..=9, 0u8..=8, 1u8..=20, 1u8..=2);
            let bonuses = (0u8..=3, 0u8..=4, 0u8..=4);
            let support = prop_oneof![Just(SupportRule::Front), Just(SupportRule::Same)];
            let tally = prop_oneof![Just(TallyRule::Weakest), Just(TallyRule::Direction)];
            (
                Just((radius, start_row)),
                1..=rows.min(16),
                stats,
                bonuses,
                1u8..=20,
                1u8..=200,
                (support, tally),
            )
        })
        .prop_map(
            |(
                (radius, start_row),
                pieces_per_side,
                (attack, armor, max_health, first_step),
                (breadth, depth, centre),
                points,
                rounds,
                (support, tally),
            )| {
                Params {
                    radius,
                    pieces_per_side,
                    start_row,
                    hoplite: KindStats { attack, armor, max_health, first_step },
                    breadth,
                    depth,
                    centre,
                    points_to_win: points,
                    round_limit: rounds,
                    support,
                    tally,
                }
            },
        )
}
