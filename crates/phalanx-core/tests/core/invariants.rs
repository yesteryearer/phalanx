//! Invariants on random play: whatever the players do, the rules keep every game well-formed.

use phalanx_core::{KindStats, Params, Phase, Reason, Ruleset, Side};

use crate::support::rng::random_plies;

/// Checks turn sequencing (spec 3.5, 3.8) on `plies` random plies under `rules`: the turn advances by
/// exactly one unless combat or the round limit ends the game, only the side starting its turn ever
/// scores, and no game outlasts the round limit. Returns how many games ended at the centre, by
/// annihilation, and at the round limit.
fn check_turn_sequencing(rules: &Ruleset, plies: usize) -> [usize; 3] {
    let last_turn = 2 * u16::from(rules.params().round_limit);
    let mut endings = [0; 3];
    random_plies(rules, 1, plies, |ply| {
        let (before, after) = (&ply.before, &ply.after);
        assert!(matches!(after.phase(), Phase::Move | Phase::Over(_)));
        let reason = after.outcome().map(|o| o.reason);
        let advances = matches!(reason, None | Some(Reason::Centre));
        assert_eq!(after.turn(), before.turn() + u16::from(advances));
        assert!(after.turn() <= last_turn);
        for side in Side::BOTH {
            let gained = u8::from(ply.report.scored() == Some(side));
            assert_eq!(after.points(side), before.points(side) + gained);
        }
        if let Some(side) = ply.report.scored() {
            assert_eq!(side, after.to_act(), "only the side starting its turn scores");
        }
        match reason {
            Some(Reason::Centre) => endings[0] += 1,
            Some(Reason::Annihilation) => endings[1] += 1,
            Some(Reason::RoundLimit) => endings[2] += 1,
            _ => {}
        }
    });
    endings
}

#[test]
fn turns_advance_and_points_are_earned() {
    // Uniformly random play under v1 never annihilates, so a one-piece skirmish in which any strike
    // kills covers that ending.
    let skirmish = Ruleset::new(Params {
        radius: 2,
        pieces_per_side: 1,
        start_row: 1,
        hoplite: KindStats { attack: 9, armor: 2, max_health: 1 },
        ..Params::default()
    })
    .unwrap();
    let [v1, small] =
        [Ruleset::default(), skirmish].map(|rules| check_turn_sequencing(&rules, 20_000));
    assert!(v1[0] > 0 && v1[2] > 0, "v1 endings (centre, annihilation, round limit): {v1:?}");
    assert!(small[1] > 0, "skirmish endings: {small:?}");
}
