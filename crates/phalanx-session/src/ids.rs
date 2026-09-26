//! Piece identifiers (design-m2-m3 section 1.3). The rules never need them, so the core has none; the
//! interface uses them to follow each piece through moves and animations.

use phalanx_core::{Action, Board, Side, State, Tile};

/// Each piece's identifier: numbered from 0 in canonical order at the start of the game, Athens first
/// and each side by tile, then following the piece wherever it moves.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct Ids(Vec<(Tile, u8)>);

impl Ids {
    /// The identifiers of a game starting from `state`.
    pub(crate) fn start(state: &State) -> Ids {
        let pieces = Side::BOTH.iter().flat_map(|&side| state.pieces(side));
        let mut ids: Vec<(Tile, u8)> = pieces.zip(0..).map(|(p, id)| (p.tile, id)).collect();
        ids.sort_unstable();
        Ids(ids)
    }

    /// The identifier of the piece on `tile`.
    pub fn of(&self, tile: Tile) -> Option<u8> {
        let at = self.0.binary_search_by_key(&tile, |&(t, _)| t).ok()?;
        Some(self.0[at].1)
    }

    /// The tile of the piece with identifier `id`.
    pub fn tile_of(&self, id: u8) -> Option<Tile> {
        self.0.iter().find(|&&(_, i)| i == id).map(|&(tile, _)| tile)
    }

    /// The identifiers on the board just after `action`, before any damage: the moving piece takes its
    /// identifier to its new tile.
    pub fn after(&self, action: Action, board: &Board) -> Ids {
        let mut ids = self.clone();
        ids.played(action, board);
        ids
    }

    /// Follows the piece that `action` moves.
    pub(crate) fn played(&mut self, action: Action, board: &Board) {
        let Action::Step { from, dir, .. } = action else { return };
        let Some(to) = board.neighbour(from, dir) else { return };
        for entry in &mut self.0 {
            if entry.0 == from {
                entry.0 = to;
            }
        }
        self.0.sort_unstable();
    }

    /// Forgets the pieces removed from `tiles`.
    pub(crate) fn removed(&mut self, tiles: &[Tile]) {
        self.0.retain(|(t, _)| !tiles.contains(t));
    }
}
