//! The network's view of a position (spec 10.1, design-achilles-v0.1 1): a token per tile with 26
//! features and a token with 13 whole-board numbers, all from the side to act's view; the moves' slots
//! and the picks' triples in that view; and the tables that tell the network where each slot's move
//! starts and ends, and how far apart any two tokens stand.

use phalanx_core::{Action, Board, Options, Phase, Ruleset, Side, State, Sym, Symmetric, Tile};

/// Features per tile token (design-achilles-v0.1 1.1).
pub const TILE_FEATURES: usize = 26;

/// Whole-board numbers, in the last token (design-achilles-v0.1 1.2).
pub const GLOBALS: usize = 13;

/// Move slots per tile (spec 10.2): a turn, a step in one of 6 directions or a two-tile step to one of
/// 12 bearings, each ending with one of 6 facings.
pub const PER_TILE: usize = 114;

/// The payoff of the latest win, which a judged position never reaches (design-achilles-v0.1 N3): a win
/// on the last turn is worth `1 − turn / 10,000` (design-diogenes D7).
pub fn latest_win(rules: &Ruleset) -> f64 {
    1.0 - f64::from(2 * u16::from(rules.params().round_limit)) / 10_000.0
}

/// Where each tile feature lies (design-achilles-v0.1 1.1). A pair is indexed by whose piece it
/// describes: the side to act's first, then the other side's.
pub mod tile {
    /// A piece here, one-hot by its facing, N clockwise to NW: six features from each.
    pub const FACING: [usize; 2] = [0, 6];
    /// A piece's health over the most a piece has.
    pub const HEALTH: [usize; 2] = [12, 13];
    /// The centre tile.
    pub const CENTRE: usize = 14;
    /// On the board: 1 on every tile, as spec 10.1's mask.
    pub const ON_BOARD: usize = 15;
    /// A piece that has not yet stepped (spec 3.6).
    pub const UNSTEPPED: [usize; 2] = [16, 17];
    /// An extra: a piece's front armor from breadth over its most, twice the breadth.
    pub const BREADTH: [usize; 2] = [18, 19];
    /// An extra: a piece's attack from depth and the centre, in half-points, over its most, six
    /// supporters' depth and the centre's.
    pub const ATTACK: [usize; 2] = [20, 21];
    /// An extra: the damage the piece here takes for certain in the combat the board holds, over the
    /// most health a piece has, and at most 1.
    pub const DAMAGE_CERTAIN: usize = 22;
    /// An extra: the most damage the piece here can take there, the same way.
    pub const DAMAGE_MOST: usize = 23;
    /// An extra: a striker with enemies in both front tiles, which picks one of them.
    pub const CHOOSER: [usize; 2] = [24, 25];
    /// The extras: the features that are 0 while they are switched off.
    pub const EXTRAS: core::ops::Range<usize> = 18..26;
}

/// Where each whole-board number lies (design-achilles-v0.1 1.2). A pair is indexed as in [`tile`].
pub mod global {
    /// A side's points over the points that win.
    pub const POINTS: [usize; 2] = [0, 1];
    /// The turn over the last turn, twice the round limit.
    pub const TURN: usize = 2;
    /// 1 while the picks of a combat are pending.
    pub const PICKS: usize = 3;
    /// An extra: a side's piece on the centre, holding it (spec 3.8).
    pub const HELD: [usize; 2] = [4, 6];
    /// An extra: a side's piece on the centre with an enemy next to it.
    pub const CONTESTED: [usize; 2] = [5, 7];
    /// An extra: a side's pieces over the pieces a side starts with.
    pub const PIECES: [usize; 2] = [8, 9];
    /// An extra: a side's total health over the most it can have.
    pub const TOTAL_HEALTH: [usize; 2] = [10, 11];
    /// 1 when Athens is the side to act (AlphaZero's colour plane).
    pub const ATHENS: usize = 12;
    /// The extras: the numbers that are 0 while they are switched off.
    pub const EXTRAS: core::ops::Range<usize> = 4..12;
}

/// The sizes of the network's inputs and outputs for a board (design-achilles-v0.1 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Tile tokens: 61 on the standard board. The whole-board token comes after them.
    pub tiles: usize,
    /// Move slots, 114 per tile: 6,954 on the standard board.
    pub slots: usize,
    /// Displacement ids, the whole-board token's included: 218 on the standard board.
    pub displacements: usize,
}

impl Layout {
    /// The layout for `board`. Its tiles lie at most twice its radius apart, and the offsets within that
    /// distance number `3n(n + 1) + 1` for n = 2R; the whole-board token adds one.
    pub fn of(board: &Board) -> Layout {
        let tiles = usize::from(board.tile_count());
        let reach = 2 * usize::from(board.radius());
        Layout { tiles, slots: tiles * PER_TILE, displacements: 3 * reach * (reach + 1) + 2 }
    }
}

/// The view of `s` under the augmentation `g` (design-achilles-v0.1 1.3): the half turn when Sparta acts,
/// so that the side to act always plays up the board, then `g`, which is the identity in play and one of
/// the twelve symmetries in training.
pub fn view(s: &State, g: Sym) -> Sym {
    let perspective = match s.to_act() {
        Side::Athens => Sym::IDENTITY,
        Side::Sparta => Sym::ROT180,
    };
    perspective.then(g)
}

/// Which of a pair of features describes `side` when `own` acts: 0 for its own, 1 for the other side's.
fn whose(side: Side, own: Side) -> usize {
    usize::from(side != own)
}

/// `value` over `most`, or 0 when nothing can be had.
fn ratio(value: f32, most: f32) -> f32 {
    if most > 0.0 { value / most } else { 0.0 }
}

/// The row of `tile` in `tiles`, if `tiles` has one.
fn row(tiles: &mut [f32], tile: Tile) -> Option<&mut [f32]> {
    let start = usize::from(tile.index()) * TILE_FEATURES;
    tiles.get_mut(start..start + TILE_FEATURES)
}

/// A count of pieces, at most 16, as a feature.
fn count(n: usize) -> f32 {
    u8::try_from(n).map_or(f32::from(u8::MAX), f32::from)
}

/// Writes the network's view of `s` through the view `v` (see [`view`]): each tile's features into its
/// row of `tiles`, [`TILE_FEATURES`] a row for every tile of the board in canonical order, and the
/// whole-board numbers into `globals` (design-achilles-v0.1 1).
///
/// The tile features are those of the position mapped by `v`, which the rules' symmetry makes the mapped
/// features of the position itself. The side to act's pieces are "own". With `extras` off, the extras are
/// 0 (design-achilles-v0.1 M3). Rows past the end of `tiles` are not written.
pub fn encode(
    rules: &Ruleset,
    s: &State,
    v: Sym,
    extras: bool,
    tiles: &mut [f32],
    globals: &mut [f32; GLOBALS],
) {
    let board = rules.board();
    let params = rules.params();
    let own = s.to_act();
    let seen = s.map(v, board);
    let health = f32::from(params.hoplite.max_health);
    let (rows, _) = tiles.as_chunks_mut::<TILE_FEATURES>();
    for (features, t) in rows.iter_mut().zip(board.tiles()) {
        features.fill(0.0);
        features[tile::ON_BOARD] = 1.0;
        features[tile::CENTRE] = f32::from(t == board.centre());
    }
    for side in Side::BOTH {
        let who = whose(side, own);
        for piece in seen.pieces(side) {
            let Some(features) = row(tiles, piece.tile) else { continue };
            features[tile::FACING[who] + usize::from(piece.facing.index())] = 1.0;
            features[tile::HEALTH[who]] = f32::from(piece.health) / health;
            features[tile::UNSTEPPED[who]] = f32::from(!piece.stepped);
        }
    }
    if extras {
        encode_extras(rules, &seen, own, tiles);
    }
    globals.fill(0.0);
    let per_side = f32::from(params.pieces_per_side);
    for side in Side::BOTH {
        let who = whose(side, own);
        globals[global::POINTS[who]] = f32::from(s.points(side)) / f32::from(params.points_to_win);
        if extras {
            let pieces = s.pieces(side);
            let total: u16 = pieces.iter().map(|p| u16::from(p.health)).sum();
            globals[global::PIECES[who]] = count(pieces.len()) / per_side;
            globals[global::TOTAL_HEALTH[who]] = f32::from(total) / (per_side * health);
        }
    }
    globals[global::TURN] = f32::from(s.turn()) / (2.0 * f32::from(params.round_limit));
    globals[global::PICKS] = f32::from(s.phase() == Phase::Combat);
    globals[global::ATHENS] = f32::from(own == Side::Athens);
    if extras && let Some((side, _)) = s.piece_at(board.centre()) {
        let who = whose(side, own);
        let flag = if rules.holds_centre(s, side) { global::HELD } else { global::CONTESTED };
        globals[flag[who]] = 1.0;
    }
}

/// The extra tile features of `seen`, the position already mapped by the view, with `own` to act.
fn encode_extras(rules: &Ruleset, seen: &State, own: Side, tiles: &mut [f32]) {
    let params = rules.params();
    let health = f32::from(params.hoplite.max_health);
    let breadth = 2.0 * f32::from(params.breadth);
    let attack = 6.0 * f32::from(params.depth) + f32::from(params.centre);
    for side in Side::BOTH {
        let who = whose(side, own);
        for piece in seen.pieces(side) {
            let bonus = rules.bonus(seen, piece.tile);
            let (Some(bonus), Some(features)) = (bonus, row(tiles, piece.tile)) else { continue };
            features[tile::BREADTH[who]] = ratio(f32::from(bonus.breadth), breadth);
            features[tile::ATTACK[who]] = ratio(f32::from(bonus.attack), attack);
        }
    }
    for range in rules.pending(seen).ranges() {
        if let Some(features) = row(tiles, range.defender) {
            features[tile::DAMAGE_CERTAIN] = (f32::from(range.min) / health).min(1.0);
            features[tile::DAMAGE_MOST] = (f32::from(range.max) / health).min(1.0);
        }
    }
    let strikers = rules.strikers(seen);
    for side in Side::BOTH {
        for st in strikers.choosers(side) {
            if let Some(features) = row(tiles, st.tile) {
                features[tile::CHOOSER[whose(side, own)]] = 1.0;
            }
        }
    }
}

/// A position encoded for the network: [`TILE_FEATURES`] features for each tile, and the whole-board
/// numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Encoded {
    /// The tiles' features, row by row in canonical order.
    pub tiles: Vec<f32>,
    /// The whole-board numbers.
    pub globals: [f32; GLOBALS],
}

impl Encoded {
    /// `s` encoded through the view `v` (see [`encode`]).
    pub fn new(rules: &Ruleset, s: &State, v: Sym, extras: bool) -> Encoded {
        let mut tiles = vec![0.0; usize::from(rules.board().tile_count()) * TILE_FEATURES];
        let mut globals = [0.0; GLOBALS];
        encode(rules, s, v, extras, &mut tiles, &mut globals);
        Encoded { tiles, globals }
    }
}

/// The slot of `action` in the view `v` (design-achilles-v0.1 1.4): the absolute index (spec 10.2) of the
/// action mapped by `v`. For `view(s, Sym::IDENTITY)` it is the core's perspective index.
pub fn slot(board: &Board, action: Action, v: Sym) -> u16 {
    action.map(v, board).index()
}

/// A striker with two targets as the network sees it (design-achilles-v0.1 1.4): its token, then its two
/// targets' tokens, front-left first as the position has them before it is mapped, all mapped by the
/// view. Bit value 0 of its pick sends it at the first target, and 1 at the second.
pub type Triple = [u8; 3];

/// Appends `side`'s strikers with two targets in the combat `s`'s board holds to `out`, in tile order,
/// each as its [`Triple`] in the view `v`: the j-th is bit j of the side's option (spec 6.7).
pub fn triples(rules: &Ruleset, s: &State, side: Side, v: Sym, out: &mut Vec<Triple>) {
    let board = rules.board();
    for st in rules.strikers(s).choosers(side) {
        if let Options::Two { left, right } = st.options {
            out.push([st.tile, left, right].map(|t| t.map(v, board).index()));
        }
    }
}

/// Each move slot's start token, end token and facing, slot by slot (design-achilles-v0.1 1.4): the start
/// is the slot's tile, the end the tile its move reaches, `None` off the board, and the facing the one it
/// ends with.
pub fn geometry(board: &Board) -> Vec<(u8, Option<u8>, u8)> {
    let slots = usize::from(board.tile_count()) * PER_TILE;
    (0..slots)
        .filter_map(|i| {
            let action = Action::from_index(board, u16::try_from(i).ok()?)?;
            let end = action.to(board).map(Tile::index);
            Some((action.piece().index(), end, action.facing().index()))
        })
        .collect()
}

/// The displacement between every pair of tokens (design-achilles-v0.1 1.4): the table, row-major over the
/// tiles in canonical order and then the whole-board token, and the number of ids.
///
/// Two tiles have the id of the offset from the first to the second, `(q₂ − q₁, r₂ − r₁)`, among all the
/// offsets within twice the board's radius, which are numbered row by row: by `dr` and then `dq`, each
/// from −2R up. That order is point-symmetric, so opposite offsets' ids sum to twice the id of (0, 0). A
/// pair with the whole-board token has the last id.
pub fn displacements(board: &Board) -> (Vec<u16>, usize) {
    let reach = 2 * i16::from(board.radius());
    let span = 2 * reach + 1;
    let cell = |dq: i16, dr: i16| usize::try_from((dr + reach) * span + dq + reach).unwrap_or(0);
    let mut ids = vec![0u16; cell(reach, reach) + 1];
    let mut next: u16 = 0;
    for dr in -reach..=reach {
        for dq in -reach..=reach {
            if dq.abs().max(dr.abs()).max((dq + dr).abs()) <= reach {
                ids[cell(dq, dr)] = next;
                next += 1;
            }
        }
    }
    let tokens = usize::from(board.tile_count()) + 1;
    let mut table = vec![next; tokens * tokens];
    let coords: Vec<(i16, i16)> = board
        .tiles()
        .filter_map(|t| board.coords(t))
        .map(|(q, r)| (i16::from(q), i16::from(r)))
        .collect();
    for (i, &from) in coords.iter().enumerate() {
        for (j, &to) in coords.iter().enumerate() {
            table[i * tokens + j] = ids[cell(to.0 - from.0, to.1 - from.1)];
        }
    }
    (table, usize::from(next) + 1)
}
