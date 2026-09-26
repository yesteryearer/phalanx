//! The uniform playout (spec 6.7): random play to the end of the game, as a leaf value.

use crate::game::{Game, Node};
use crate::rng::SplitMix64;

/// Plays uniformly at random from `s` until the game ends, and returns the first player's payoff.
///
/// At a [`Node::Move`] it lists the actions into `actions` and takes one with `below(len)`. At a
/// [`Node::Joint`] it draws the first player's option, then the second's. Every choice draws one number,
/// forced or not, so the stream never depends on how many choices were forced. `actions` is the caller's
/// buffer: once it has grown, a playout allocates nothing. It gives `None` only for a game that breaks the
/// contract, by listing no actions at a move or refusing a play it offered.
pub fn playout<G: Game>(
    game: &G,
    s: &G::State,
    rng: &mut SplitMix64,
    actions: &mut Vec<G::Action>,
) -> Option<f32> {
    let mut s = *s;
    loop {
        s = match game.node(&s) {
            Node::Over(payoff) => return Some(payoff),
            Node::Move(_) => {
                game.actions(&s, actions);
                let drawn = usize::try_from(rng.below(actions.len() as u64)).ok()?;
                game.play(&s, *actions.get(drawn)?)?
            }
            Node::Joint(counts) => {
                let picks = counts.map(|n| u32::try_from(rng.below(u64::from(n))).unwrap_or(0));
                game.play_joint(&s, picks)?
            }
        };
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "the toys' payoffs are exact binary fractions")]
mod tests {
    use super::playout;
    use crate::game::{Game, Player};
    use crate::rng::SplitMix64;
    use crate::toys::{BIASED_RPS, Explicit, MINIMAX, MOVE_THEN_JOINT, Nim, NimState, PENNIES};

    /// The playout from `s` with each seed.
    fn payoffs<G: Game>(game: &G, s: G::State, seeds: [u64; 3]) -> [Option<f32>; 3] {
        let mut actions = Vec::new();
        seeds.map(|seed| playout(game, &s, &mut SplitMix64::new(seed), &mut actions))
    }

    fn from_root(toy: Explicit) -> [f32; 3] {
        payoffs(&toy, 0, [0, 1, 3]).map(|payoff| payoff.expect("the toys keep the contract"))
    }

    /// Each payoff below follows from `SplitMix64`'s first draws (design-search B2): for example, seed 0
    /// draws 2 of 3 at MINIMAX's root (C), then 1 of 3 for Second, which is −¼.
    #[test]
    fn seeded_playouts_of_the_toys() {
        assert_eq!(from_root(MINIMAX), [-0.25, 0.5, -1.0]);
        assert_eq!(from_root(PENNIES), [-1.0, 1.0, -1.0]);
        assert_eq!(from_root(BIASED_RPS), [0.5, -0.5, 1.0]);
        assert_eq!(from_root(MOVE_THEN_JOINT), [0.5, -0.25, 0.75]);
        let nim = Nim { take: 3 };
        let seven = NimState { stones: 7, to_move: Player::First };
        // Seed 0 takes 3, 2, 1, 1; seed 1 takes 2, 3, 2; seed 3 takes 1, 3, 2, 1.
        assert_eq!(payoffs(&nim, seven, [0, 1, 3]), [Some(-1.0), Some(1.0), Some(-1.0)]);
    }

    #[test]
    fn a_finished_game_draws_nothing() {
        let mut rng = SplitMix64::new(5);
        let mut actions = Vec::new();
        let over = NimState { stones: 0, to_move: Player::First };
        assert_eq!(playout(&Nim { take: 3 }, &over, &mut rng, &mut actions), Some(-1.0));
        assert_eq!(rng, SplitMix64::new(5), "no number was drawn");
    }

    #[test]
    fn a_forced_choice_still_draws() {
        // One stone left: the only action is to take it, and it costs one number.
        let mut rng = SplitMix64::new(5);
        let last_stone = NimState { stones: 1, to_move: Player::Second };
        assert_eq!(playout(&Nim { take: 3 }, &last_stone, &mut rng, &mut Vec::new()), Some(-1.0));
        let mut one_draw = SplitMix64::new(5);
        let _ = one_draw.next_u64();
        assert_eq!(rng, one_draw);
    }
}
