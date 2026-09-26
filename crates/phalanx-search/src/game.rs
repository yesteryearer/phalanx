//! The interface the search works through (spec 6.7): who decides at each position, what they may do,
//! and where it leads.

/// One of the two players. The first moves first; in Phalanx it is Athens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub enum Player {
    /// The player who moves first.
    First,
    /// The other player.
    Second,
}

impl Player {
    /// Both players, the first first.
    pub const BOTH: [Player; 2] = [Player::First, Player::Second];

    /// The opponent.
    pub const fn other(self) -> Player {
        match self {
            Player::First => Player::Second,
            Player::Second => Player::First,
        }
    }

    /// The player's place in per-player arrays: 0 for the first, 1 for the second.
    pub const fn index(self) -> usize {
        match self {
            Player::First => 0,
            Player::Second => 1,
        }
    }
}

/// Who decides at a position, or how the game ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Node {
    /// The player picks one of the position's actions.
    Move(Player),
    /// Both players pick at the same moment, neither seeing the other's pick: each an option below its
    /// count, the first player's count first. A player with nothing to choose has one option.
    Joint([u32; 2]),
    /// The game is over. The payoff is the first player's; the second's is its negation.
    Over(f32),
}

/// A two-player, zero-sum game, as the search sees it (spec 6.7).
///
/// The contract, which every implementation's tests check:
/// - [`actions`](Game::actions) clears `out` and fills it with the position's actions, distinct and in a
///   fixed order: at least one at a [`Node::Move`], and none anywhere else.
/// - [`play`](Game::play) gives the position after one of those actions, and
///   [`play_joint`](Game::play_joint) the position after picks below the counts of a [`Node::Joint`].
///   Any other action or pick gives `None`: no call panics, and a search that passes the wrong position's
///   action finds out at once.
/// - Every sequence of plays reaches [`Node::Over`].
///
/// A game is a value the search borrows: every method takes `&self`, so searches on several threads can
/// share one.
pub trait Game {
    /// A position. Copying it must be cheap: the search keeps many.
    type State: Copy;
    /// An action at a [`Node::Move`].
    type Action: Copy + Eq;

    /// Who decides at `s`, or how the game ended.
    fn node(&self, s: &Self::State) -> Node;

    /// The actions at `s`, written into `out` after clearing it.
    fn actions(&self, s: &Self::State, out: &mut Vec<Self::Action>);

    /// The position after the player to move takes `a`, or `None` when `s` does not offer `a`.
    fn play(&self, s: &Self::State, a: Self::Action) -> Option<Self::State>;

    /// The position after both players' picks, the first player's first, or `None` unless `s` is a
    /// joint pick and each pick is below its count.
    fn play_joint(&self, s: &Self::State, picks: [u32; 2]) -> Option<Self::State>;
}

#[cfg(test)]
mod tests {
    use super::Player;

    #[test]
    fn players() {
        assert_eq!(Player::BOTH, [Player::First, Player::Second]);
        assert_eq!(Player::First.other(), Player::Second);
        assert_eq!(Player::Second.other(), Player::First);
        assert_eq!(Player::BOTH.map(Player::index), [0, 1]);
    }
}
