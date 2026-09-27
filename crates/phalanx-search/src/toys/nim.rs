//! One-pile Nim (spec 6.7).

use crate::game::{Game, Node, Player};

/// One pile of stones. The players take turns removing between 1 and `take` stones, at least 1, and
/// whoever takes the last stone wins.
///
/// With `take = 3`, the player to move loses exactly when the stones are a multiple of 4; otherwise its
/// one winning move takes the remainder, leaving a multiple of 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nim {
    /// The most stones a player may take at once.
    pub take: u8,
}

/// A position of Nim: the stones left, and whose turn it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NimState {
    /// The stones left in the pile.
    pub stones: u8,
    /// Whose turn it is.
    pub to_move: Player,
}

impl Game for Nim {
    type State = NimState;
    /// The number of stones taken.
    type Action = u8;

    fn node(&self, s: &NimState) -> Node {
        if s.stones > 0 {
            return Node::Move(s.to_move);
        }
        // The player to move faces an empty pile: the other took the last stone.
        Node::Over(if s.to_move == Player::Second { 1.0 } else { -1.0 })
    }

    fn actions(&self, s: &NimState, out: &mut Vec<u8>) {
        out.clear();
        out.extend(1..=self.take.min(s.stones));
    }

    fn play(&self, s: &NimState, taken: u8) -> Option<NimState> {
        if !(1..=self.take.min(s.stones)).contains(&taken) {
            return None;
        }
        Some(NimState { stones: s.stones - taken, to_move: s.to_move.other() })
    }

    fn play_joint(&self, _: &NimState, _: [u32; 2]) -> Option<NimState> {
        None
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "Nim's payoffs are exactly 1 and -1")]
mod tests {
    use super::{Nim, NimState};
    use crate::game::{Game, Node, Player};

    const NIM: Nim = Nim { take: 3 };

    fn at(stones: u8, to_move: Player) -> NimState {
        NimState { stones, to_move }
    }

    /// The exact value to the first player, by negamax over every line of play.
    fn value(s: NimState) -> f32 {
        match NIM.node(&s) {
            Node::Over(payoff) => payoff,
            Node::Move(player) => {
                let mut actions = Vec::new();
                NIM.actions(&s, &mut actions);
                let values =
                    actions.iter().map(|&a| value(NIM.play(&s, a).expect("a listed action")));
                match player {
                    Player::First => values.fold(f32::NEG_INFINITY, f32::max),
                    Player::Second => values.fold(f32::INFINITY, f32::min),
                }
            }
            Node::Joint(_) => panic!("Nim has no joint picks"),
        }
    }

    #[test]
    fn the_player_to_move_loses_on_multiples_of_four() {
        for stones in 0..=12u8 {
            for player in Player::BOTH {
                let wins_for_mover = !stones.is_multiple_of(4);
                let first_wins = wins_for_mover == (player == Player::First);
                assert_eq!(
                    value(at(stones, player)),
                    if first_wins { 1.0 } else { -1.0 },
                    "{stones} stones, {player:?} to move"
                );
            }
        }
    }

    #[test]
    fn the_one_winning_move_takes_the_remainder() {
        for stones in 1..=12u8 {
            let s = at(stones, Player::First);
            let mut actions = Vec::new();
            NIM.actions(&s, &mut actions);
            let winning: Vec<u8> = actions
                .iter()
                .copied()
                .filter(|&a| value(NIM.play(&s, a).unwrap()) > 0.0)
                .collect();
            let expected: Vec<u8> =
                if stones.is_multiple_of(4) { vec![] } else { vec![stones % 4] };
            assert_eq!(winning, expected, "{stones} stones");
        }
    }

    #[test]
    fn positions_and_moves() {
        let mut actions = vec![9];
        NIM.actions(&at(7, Player::First), &mut actions);
        assert_eq!(actions, [1, 2, 3], "the buffer is cleared first");
        NIM.actions(&at(2, Player::Second), &mut actions);
        assert_eq!(actions, [1, 2]);
        NIM.actions(&at(0, Player::Second), &mut actions);
        assert!(actions.is_empty(), "nothing to take from an empty pile");
        assert_eq!(NIM.play(&at(7, Player::First), 3), Some(at(4, Player::Second)));
        assert_eq!(NIM.node(&at(0, Player::Second)), Node::Over(1.0), "First took the last stone");
        assert_eq!(NIM.node(&at(0, Player::First)), Node::Over(-1.0));
    }

    #[test]
    fn moves_the_pile_does_not_offer_are_refused() {
        let s = at(2, Player::First);
        for taken in [0, 3, 4, 255] {
            assert_eq!(NIM.play(&s, taken), None, "taking {taken}");
        }
        assert_eq!(NIM.play(&at(0, Player::First), 1), None, "an empty pile");
        assert_eq!(NIM.play_joint(&s, [0, 0]), None);
    }
}
