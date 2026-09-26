//! Proptest strategies shared by the modules' laws.

use proptest::prelude::*;

use crate::hex::Facing;
use crate::list::List;
use crate::ruleset::Ruleset;
use crate::state::{Kind, Phase, Piece, State};

prop_compose! {
    /// A valid position in phase M or C under the default ruleset: 1 to 6 pieces a side on
    /// distinct tiles, any facings and health, any turn, points below the target.
    pub(crate) fn arb_state()(
        tiles in proptest::collection::btree_set(0u8..61, 2..=12),
        split_seed in any::<usize>(),
        looks in proptest::collection::vec((0u8..6, 1u8..=4), 12),
        turn in 1u16..=120,
        points in (0u8..5, 0u8..5),
        combat in any::<bool>(),
    ) -> State {
        let tiles: Vec<u8> = tiles.into_iter().collect();
        let n = tiles.len();
        let (lo, hi) = (n.saturating_sub(6).max(1), 6.min(n - 1));
        let split = lo + split_seed % (hi - lo + 1);
        let board = Ruleset::default().board().clone();
        let mut armies = [List::new(), List::new()];
        for (i, &index) in tiles.iter().enumerate() {
            let (facing, health) = looks[i];
            let piece = Piece { tile: board.tile_at(index).unwrap(), facing: Facing::new(facing), health, kind: Kind::Hoplite };
            assert!(armies[usize::from(i >= split)].push(piece));
        }
        State { armies, points: [points.0, points.1], turn, phase: if combat { Phase::Combat } else { Phase::Move } }
    }
}
