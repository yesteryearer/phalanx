//! Proptest strategies shared by the modules' laws.

use proptest::prelude::*;

use crate::hex::Facing;
use crate::list::List;
use crate::ruleset::Ruleset;
use crate::state::{Kind, Phase, Piece, State};

prop_compose! {
    /// A valid position in phase M or C under the default ruleset: 1 to 11 pieces a side on distinct
    /// tiles, the two sides mixed across the board, any facings and health, stepped or not, any turn,
    /// points below the target.
    pub(crate) fn arb_state()(
        tiles in proptest::collection::btree_set(0u8..61, 2..=22)
            .prop_map(|tiles| tiles.into_iter().collect::<Vec<u8>>())
            .prop_shuffle(),
        split_seed in any::<usize>(),
        looks in proptest::collection::vec((0u8..6, 1u8..=4, any::<bool>()), 22),
        turn in 1u16..=120,
        points in (0u8..5, 0u8..5),
        combat in any::<bool>(),
    ) -> State {
        // The tiles come shuffled, so splitting them mixes the sides: an enemy may stand between friends.
        let n = tiles.len();
        let (lo, hi) = (n.saturating_sub(11).max(1), 11.min(n - 1));
        let split = lo + split_seed % (hi - lo + 1);
        let board = Ruleset::default().board().clone();
        let mut armies = [List::new(), List::new()];
        for (i, &index) in tiles.iter().enumerate() {
            let (facing, health, stepped) = looks[i];
            let piece = Piece { tile: board.tile_at(index).unwrap(), facing: Facing::new(facing), health, kind: Kind::Hoplite, stepped };
            assert!(armies[usize::from(i >= split)].push(piece));
        }
        for army in &mut armies {
            army.as_mut_slice().sort_unstable_by_key(|piece| piece.tile);
        }
        State { armies, points: [points.0, points.1], turn, phase: if combat { Phase::Combat } else { Phase::Move } }
    }
}

#[cfg(test)]
mod tests {
    use proptest::strategy::{Strategy, ValueTree};
    use proptest::test_runner::TestRunner;

    use super::arb_state;
    use crate::state::Side;

    #[test]
    fn random_states_reach_full_armies_and_mixed_sides() {
        let mut runner = TestRunner::deterministic();
        let (mut full, mut mixed) = (false, false);
        for _ in 0..1000 {
            let s = arb_state().new_tree(&mut runner).unwrap().current();
            let [athens, sparta] = Side::BOTH.map(|side| s.pieces(side));
            for army in [athens, sparta] {
                assert!((1..=11).contains(&army.len()), "{s:?}");
                assert!(
                    army.windows(2).all(|w| w[0].tile < w[1].tile),
                    "sorted and distinct: {s:?}"
                );
            }
            assert!(athens.iter().all(|a| sparta.iter().all(|b| a.tile != b.tile)), "{s:?}");
            full |= athens.len() == 11 || sparta.len() == 11;
            // Mixed: an enemy stands somewhere among a side's tiles, in tile order.
            mixed |= athens.first().zip(sparta.last()).is_some_and(|(a, b)| a.tile < b.tile)
                && athens.last().zip(sparta.first()).is_some_and(|(a, b)| a.tile > b.tile);
        }
        assert!(full, "some army holds 11");
        assert!(mixed, "the sides mix");
    }
}
