//! Laws the players obey on random positions (design-search A2, A4): picks always fit, and both sides are
//! treated alike.

use std::fmt::Write as _;

use phalanx_ai::{OneMove, Player, stand_in};
use phalanx_core::{Facing, Phase, Piece, Ruleset, Side, State, Sym, Symmetric};
use proptest::prelude::*;

/// A position under the default rules, written as PPN: `tiles` in canonical order are split between the
/// sides at `split`, and each piece takes its facing, health and whether it has stepped from `looks`.
fn position(
    tiles: &[u8],
    split: usize,
    looks: &[(u8, u8, bool)],
    turn: u16,
    combat: bool,
) -> State {
    let rules = Ruleset::default();
    let board = rules.board();
    let mut armies: [Vec<(u8, u8, u8, bool)>; 2] = [Vec::new(), Vec::new()];
    for (i, (&tile, &(facing, health, stepped))) in tiles.iter().zip(looks).enumerate() {
        armies[usize::from(i >= split)].push((tile, facing, health, stepped));
    }
    let phase = if combat { 'C' } else { 'M' };
    let mut text = format!("{} {phase} {turn} 1-2", Side::to_act_on(turn).letter());
    for (side, army) in Side::BOTH.into_iter().zip(&mut armies) {
        army.sort_unstable();
        for &(tile, facing, health, stepped) in army.iter() {
            let name = board.name(board.tile_at(tile).expect("a tile of the board")).to_string();
            let star = if stepped { "" } else { "*" };
            let _ = write!(
                text,
                " {}H{name}{}{health}{star}",
                side.letter(),
                Facing::new(facing).code()
            );
        }
    }
    rules.parse(&text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

prop_compose! {
    /// A position awaiting an action, or with its combat pending: 1 to 11 pieces a side on distinct
    /// tiles, the sides mixed, on turns up to 118 so that its flip, a turn later, ends like it.
    fn arb_position(combat: bool)(
        tiles in proptest::collection::btree_set(0u8..61, 2..=22)
            .prop_map(|tiles| tiles.into_iter().collect::<Vec<u8>>())
            .prop_shuffle(),
        split_seed in any::<usize>(),
        looks in proptest::collection::vec((0u8..6, 1u8..=4, any::<bool>()), 22),
        turn in 1u16..=118,
    ) -> State {
        let n = tiles.len();
        let (low, high) = (n.saturating_sub(11).max(1), 11.min(n - 1));
        position(&tiles, low + split_seed % (high - low + 1), &looks, turn, combat)
    }
}

/// The position turned half a turn, with the sides swapped and the turn moved on by one, so that the
/// other side acts: the same position from the other side's seat.
fn flip(rules: &Ruleset, s: &State) -> State {
    let board = rules.board();
    let turned = s.map(Sym::ROT180, board);
    let piece = |side: Side, p: &Piece| {
        let star = if p.stepped { "" } else { "*" };
        format!(" {}H{}{}{}{star}", side.letter(), board.name(p.tile), p.facing.code(), p.health)
    };
    let phase = if s.phase() == Phase::Combat { 'C' } else { 'M' };
    let turn = s.turn() + 1;
    let mut text = format!(
        "{} {phase} {turn} {}-{}",
        Side::to_act_on(turn).letter(),
        s.points(Side::Sparta),
        s.points(Side::Athens)
    );
    for side in Side::BOTH {
        for p in turned.pieces(side.other()) {
            text += &piece(side, p);
        }
    }
    rules.parse(&text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn stand_in_picks_fit_and_treat_both_sides_alike(s in arb_position(true)) {
        let rules = Ruleset::default();
        let flipped = flip(&rules, &s);
        for side in Side::BOTH {
            let picks = stand_in(&rules, &s, side);
            prop_assert_eq!(rules.validate_assignment(&s, side, &picks), Ok(()));
            prop_assert_eq!(stand_in(&rules, &flipped, side.other()), picks.map(Sym::ROT180, rules.board()));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// At temperature 0 the one-move player makes the same choice from either side's seat.
    #[test]
    fn the_one_move_player_treats_both_sides_alike(s in arb_position(false)) {
        let rules = Ruleset::default();
        let choose = |position: &State| OneMove::new(rules.clone(), 1, 0.0).choose_action(position);
        let chosen = choose(&s).map(|a| a.map(Sym::ROT180, rules.board()));
        prop_assert_eq!(choose(&flip(&rules, &s)), chosen);
    }
}
