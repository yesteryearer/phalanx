//! Invariants on random play (spec 11.2): whatever the players do, under any ruleset, every game stays
//! well-formed and ends, and no sequence of calls panics.

use std::collections::BTreeSet;

use phalanx_core::{
    Action, Assignment, KindStats, Options, Params, Phase, Pick, Reason, Ruleset, Side, State,
    SupportRule, Sym, Symmetric, TallyRule, Tile,
};
use proptest::prelude::*;

use crate::laws;
use crate::support::rng::{Ply, SplitMix64, random_game, random_plies, random_ply};
use crate::support::strategies::arb_params;

/// The invariants of every transition (spec 11.2): pieces stand on distinct tiles of the board with
/// health in range, and the report names exactly those that fell; the turn advances by exactly one
/// unless combat or the round limit ends the game, and never passes the limit; only the side starting
/// its turn scores, one point at a time, never past the target.
fn assert_invariants(rules: &Ruleset, ply: &Ply) {
    let p = rules.params();
    let (before, after) = (&ply.before, &ply.after);
    let pieces = |s: &State| {
        s.pieces(Side::Athens).iter().chain(s.pieces(Side::Sparta)).copied().collect::<Vec<_>>()
    };
    let mut tiles = BTreeSet::new();
    for piece in pieces(after) {
        assert!(rules.board().contains(piece.tile), "off the board: {piece:?}");
        assert!(tiles.insert(piece.tile), "two pieces on {:?}", piece.tile);
        assert!(
            (1..=p.hoplite.max_health).contains(&piece.health),
            "health out of range: {piece:?}"
        );
    }
    let mut fell: Vec<Tile> = pieces(&ply.combat)
        .into_iter()
        .filter(|q| after.piece_at(q.tile).is_none())
        .map(|q| q.tile)
        .collect();
    fell.sort_unstable();
    assert_eq!(ply.report.removed(), fell, "the removed pieces");
    assert_eq!(ply.report.outcome(), after.outcome());
    assert!(matches!(after.phase(), Phase::Move | Phase::Over(_)));
    let reason = after.outcome().map(|o| o.reason);
    let advances = matches!(reason, None | Some(Reason::Centre));
    assert_eq!(after.turn(), before.turn() + u16::from(advances), "the turn");
    assert!(after.turn() <= 2 * u16::from(p.round_limit), "past the round limit");
    for side in Side::BOTH {
        let gained = u8::from(ply.report.scored() == Some(side));
        assert_eq!(after.points(side), before.points(side) + gained, "points");
        assert!(after.points(side) <= p.points_to_win, "points past the target");
    }
    if let Some(side) = ply.report.scored() {
        assert_eq!(side, after.to_act(), "only the side starting its turn scores");
    }
}

/// Plays `plies` random plies under `rules`, checking every transition; returns how many games ended
/// at the centre, by annihilation and at the round limit.
fn endings(rules: &Ruleset, plies: usize) -> [usize; 3] {
    let mut endings = [0; 3];
    random_plies(rules, 1, plies, |ply| {
        assert_invariants(rules, ply);
        match ply.after.outcome().map(|o| o.reason) {
            Some(Reason::Centre) => endings[0] += 1,
            Some(Reason::Annihilation) => endings[1] += 1,
            Some(Reason::RoundLimit) => endings[2] += 1,
            _ => {}
        }
    });
    endings
}

#[test]
fn every_ending_is_reached_well_formed() {
    // Uniformly random play seldom annihilates, so a one-piece skirmish in which any strike kills
    // covers that ending too.
    let skirmish = Ruleset::new(Params {
        radius: 2,
        pieces_per_side: 1,
        start_row: 1,
        hoplite: KindStats { attack: 9, armor: 2, max_health: 1, first_step: 2 },
        ..Params::default()
    })
    .unwrap();
    let [standard, small] = [Ruleset::default(), skirmish].map(|rules| endings(&rules, 20_000));
    assert!(
        standard[0] > 0 && standard[2] > 0,
        "standard endings (centre, annihilation, round limit): {standard:?}"
    );
    assert!(small[1] > 0, "skirmish endings: {small:?}");
}

/// The largest ruleset spec 4 allows, with the hardest strikes and the longest games: radius 8, sixteen
/// pieces a side, attack 9, depth 4 per supporter and 4 more on the centre against armor 0, breadth 3,
/// health 20, 20 points and 200 rounds. The dev profile checks every addition for overflow. Under both
/// support rules, v2's allowing six supporters, the most depth there can be, and v3's five; and under
/// both tallies, the weakest direction's and v4's per direction.
#[test]
fn the_extreme_ruleset_plays_out() {
    for (support, tally) in [
        (SupportRule::Front, TallyRule::Weakest),
        (SupportRule::Same, TallyRule::Weakest),
        (SupportRule::Front, TallyRule::Direction),
        (SupportRule::Same, TallyRule::Direction),
    ] {
        let rules = Ruleset::new(Params {
            radius: 8,
            pieces_per_side: 16,
            start_row: 1,
            hoplite: KindStats { attack: 9, armor: 0, max_health: 20, first_step: 2 },
            breadth: 3,
            depth: 4,
            centre: 4,
            points_to_win: 20,
            round_limit: 200,
            support,
            tally,
        })
        .unwrap();
        let mut rng = SplitMix64::new(3);
        for _ in 0..3 {
            let end = random_game(&rules, &mut rng, |ply| assert_invariants(&rules, ply));
            assert!(end.outcome().is_some(), "outlasted its round limit: {}", rules.show(&end));
        }
    }
}

/// One engine call with arbitrary arguments. Action indices and tiles come from the radius-8 board, so
/// many do not exist on the board being played; `Play` and `Fight` also move the game on legally.
#[derive(Clone, Debug)]
enum Call {
    Legal,
    Play(u16),
    Apply(u16),
    Preview(u16),
    Strikers,
    Strike(u8, u8),
    Walls,
    Supports,
    Bonus(u8),
    Pending,
    Fight(u32),
    Resolve(Vec<(u8, u8)>, Vec<(u8, u8)>),
    Map(u8, bool),
    Show,
}

fn arb_call() -> impl Strategy<Value = Call> {
    let index = 0u16..217 * 114;
    let tile = 0u8..217;
    let picks = proptest::collection::vec((tile.clone(), tile.clone()), 0..4);
    prop_oneof![
        Just(Call::Legal),
        any::<u16>().prop_map(Call::Play),
        index.clone().prop_map(Call::Apply),
        index.prop_map(Call::Preview),
        Just(Call::Strikers),
        (tile.clone(), tile.clone()).prop_map(|(a, d)| Call::Strike(a, d)),
        Just(Call::Walls),
        Just(Call::Supports),
        tile.prop_map(Call::Bonus),
        Just(Call::Pending),
        any::<u32>().prop_map(Call::Fight),
        (picks.clone(), picks).prop_map(|(a, s)| Call::Resolve(a, s)),
        (0u8..6, any::<bool>()).prop_map(|(r, m)| Call::Map(r, m)),
        Just(Call::Show),
    ]
}

/// Each side's picks for `s`'s combat: bit `i` of `bits` sends striker `i`, if it has two options,
/// left (0) or right (1).
fn valid_picks(rules: &Ruleset, s: &State, bits: u32) -> [Assignment; 2] {
    let mut picks = [Assignment::new(), Assignment::new()];
    for (i, st) in rules.strikers(s).as_slice().iter().enumerate() {
        if let Options::Two { left, right } = st.options {
            let target = if (bits >> (i % 32)) & 1 == 0 { left } else { right };
            let _ = picks[usize::from(st.side == Side::Sparta)]
                .insert(Pick { striker: st.tile, target });
        }
    }
    picks
}

proptest! {
    /// Under any valid ruleset every random game ends within its round limit, every transition keeps
    /// the invariants, and one ply in sixteen is checked against the ply laws as well.
    #[test]
    fn every_game_ends_well_formed_under_any_ruleset(params in arb_params(), seed in any::<u64>()) {
        let rules = Ruleset::new(params).unwrap();
        let mut rng = SplitMix64::new(seed);
        let mut n = 0usize;
        let end = random_game(&rules, &mut rng, |ply| {
            assert_invariants(&rules, ply);
            if n.is_multiple_of(16) {
                let at = format!("{rules}, ply {n}");
                laws::assert_equivariant(&rules, ply, &at);
                laws::assert_preview_foretells(&rules, ply, &at);
            }
            n += 1;
        });
        prop_assert!(end.outcome().is_some(), "outlasted its round limit: {}", rules.show(&end));
    }

    /// No sequence of calls panics (spec 6.3), whatever the input: any action index, tiles from a larger
    /// board, calls in the wrong phase, and positions from another ruleset.
    #[test]
    fn no_call_sequence_panics(
        params in arb_params(),
        other in arb_params(),
        seed in any::<u64>(),
        warmup in 0usize..40,
        calls in proptest::collection::vec(arb_call(), 0..40),
    ) {
        let rules = Ruleset::new(params).unwrap();
        let foreign = Ruleset::new(other).unwrap();
        let big = Ruleset::new(Params { radius: 8, start_row: 1, pieces_per_side: 1, ..Params::default() }).unwrap();
        let tile = |i: u8| big.board().tile_at(i).unwrap();
        // A position from random play under the other ruleset: its tiles, turn and points need not fit.
        let mut rng = SplitMix64::new(seed);
        let mut state = foreign.initial();
        for _ in 0..warmup {
            if state.outcome().is_some() {
                break;
            }
            state = random_ply(&foreign, &state, &mut rng).after;
        }
        for call in calls {
            match call {
                Call::Legal => {
                    let _ = rules.legal_actions(&state).count();
                }
                Call::Play(k) => {
                    let count = rules.legal_actions(&state).count();
                    if count > 0
                        && let Some(a) = rules.legal_actions(&state).nth(usize::from(k) % count)
                        && let Ok(next) = rules.apply_action(&state, a)
                    {
                        state = next;
                    }
                }
                Call::Apply(i) => {
                    if let Some(a) = Action::from_index(big.board(), i)
                        && let Ok(next) = rules.apply_action(&state, a)
                    {
                        state = next;
                    }
                }
                Call::Preview(i) => {
                    if let Some(a) = Action::from_index(big.board(), i) {
                        let _ = rules.preview(&state, a);
                    }
                }
                Call::Strikers => {
                    let _ = rules.strikers(&state);
                }
                Call::Strike(a, d) => {
                    let _ = rules.strike(&state, tile(a), tile(d));
                }
                Call::Walls => {
                    let _ = rules.walls(&state).count();
                }
                Call::Supports => {
                    let _ = rules.supports(&state).count();
                }
                Call::Bonus(t) => {
                    let _ = rules.bonus(&state, tile(t));
                }
                Call::Pending => {
                    let _ = rules.pending(&state);
                }
                Call::Fight(bits) => {
                    let [athens, sparta] = valid_picks(&rules, &state, bits);
                    if let Ok((next, _)) = rules.resolve_combat(&state, &athens, &sparta) {
                        state = next;
                    }
                }
                Call::Resolve(athens, sparta) => {
                    let [athens, sparta] = [athens, sparta].map(|list| {
                        let mut a = Assignment::new();
                        for (s, t) in list {
                            let _ = a.insert(Pick { striker: tile(s), target: tile(t) });
                        }
                        a
                    });
                    if let Ok((next, _)) = rules.resolve_combat(&state, &athens, &sparta) {
                        state = next;
                    }
                }
                Call::Map(rot, mirror) => {
                    let _ = state.map(Sym::new(rot, mirror), rules.board());
                }
                Call::Show => {
                    let _ = rules.show(&state).to_string();
                }
            }
        }
    }
}
