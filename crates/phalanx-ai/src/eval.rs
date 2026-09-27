//! The evaluation (spec 7): a position's terms from one side's view, as integers, and their score.

use phalanx_core::{Board, Dir, Piece, Ruleset, Side, State, Tile};

/// The most pieces a side can have (spec 4).
const MOST: usize = 16;

/// A position's terms from one side's view (spec 7), each pair as (mine, theirs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Terms {
    /// Pieces.
    pub pieces: [u8; 2],
    /// Total health.
    pub health: [u16; 2],
    /// Wall pairs (spec 3.3), each counted once, for the side of its members.
    pub walls: [u8; 2],
    /// Exposure: for each piece, its empty on-board side and rear tiles that are next to an enemy piece.
    pub exposure: [u8; 2],
    /// Points.
    pub points: [u8; 2],
    /// 1 while a piece of mine stands on the centre, −1 while one of theirs does, and 0 while it is empty.
    pub centre: i8,
    /// Pieces on the centre's six neighbours.
    pub adjacent: [u8; 2],
    /// Each side's nearest distance to the centre, over its pieces.
    pub centre_distance: [u8; 2],
    /// My pieces' distances to their nearest enemy piece, summed.
    pub nearest: u16,
}

/// Which side's piece stands on each tile, by tile index.
type Owners = [Option<Side>; 256];

/// Whether each tile is next to one of a side's pieces, by tile index.
type Near = [bool; 256];

/// A position's terms from `side`'s view (spec 7).
pub fn terms(rules: &Ruleset, s: &State, side: Side) -> Terms {
    let [athens, sparta] = views(rules, s);
    if side == Side::Athens { athens } else { sparta }
}

/// A position's terms from each side's view, Athens' first (spec 7).
///
/// The two views share every count but the nearest-enemy term, so both come from one pass, which costs
/// little more than one view would. The pass builds one table of owners and one of the tiles next to
/// each side's pieces, finds the walls once, and looks each piece's coordinates up once.
pub(crate) fn views(rules: &Ruleset, s: &State) -> [Terms; 2] {
    let board = rules.board();
    let owners = owners(s);
    let owner = |t: Tile| owners[usize::from(t.index())];
    let armies = Side::BOTH.map(|side| s.pieces(side));
    let near = armies.map(|army| next_to(board, army));
    let coordinates = armies.map(|army| coordinates(board, army));
    let at = |i: usize| &coordinates[i].0[..coordinates[i].1];
    let hub = board.coords(board.centre()).unwrap_or_default();
    let count = |n: usize| u8::try_from(n).unwrap_or(u8::MAX);
    // Each side's counts, Athens' first: Athens' view as it stands, and Sparta's view swapped.
    let (mut pieces, mut health, mut exposure) = ([0; 2], [0; 2], [0; 2]);
    let (mut points, mut adjacent, mut centre_distance) = ([0; 2], [0; 2], [0; 2]);
    for (i, side) in Side::BOTH.into_iter().enumerate() {
        let army = armies[i];
        pieces[i] = count(army.len());
        health[i] = army.iter().map(|p| u16::from(p.health)).sum();
        exposure[i] = army.iter().map(|&p| exposed(board, &owners, &near[1 - i], p)).sum();
        points[i] = s.points(side);
        adjacent[i] = count(at(i).iter().filter(|&&c| steps(c, hub) == 1).count());
        centre_distance[i] = at(i).iter().map(|&c| steps(c, hub)).min().unwrap_or(0);
    }
    let mut walls = [0; 2];
    for wall in rules.walls(s) {
        if let Some(members) = owner(wall.left) {
            walls[usize::from(members == Side::Sparta)] += 1;
        }
    }
    let centre = match owner(board.centre()) {
        Some(Side::Athens) => 1,
        Some(Side::Sparta) => -1,
        None => 0,
    };
    let nearest = nearest(at(0), at(1));
    let athens = Terms {
        pieces,
        health,
        walls,
        exposure,
        points,
        centre,
        adjacent,
        centre_distance,
        nearest: nearest[0],
    };
    let sparta = Terms {
        pieces: swapped(pieces),
        health: swapped(health),
        walls: swapped(walls),
        exposure: swapped(exposure),
        points: swapped(points),
        centre: -centre,
        adjacent: swapped(adjacent),
        centre_distance: swapped(centre_distance),
        nearest: nearest[1],
    };
    [athens, sparta]
}

/// The terms' score (spec 7), added in the simulator's order so that the result is exactly the same on
/// every platform: 20 a piece, 1 a point of health, 0.8 a wall pair, −1.5 an exposed tile, 25 a point,
/// ±8 for the centre, 4 a piece next to it, 1 a tile of the other side's distance to it less mine, and
/// −0.6 a tile of my average distance to the nearest enemy.
pub fn score(t: &Terms) -> f64 {
    let diff = |[mine, theirs]: [u8; 2]| f64::from(mine) - f64::from(theirs);
    let mut v = 20.0 * diff(t.pieces) + (f64::from(t.health[0]) - f64::from(t.health[1]));
    v += 0.8 * diff(t.walls);
    v -= 1.5 * diff(t.exposure);
    v += 25.0 * diff(t.points);
    v += 8.0 * f64::from(t.centre);
    v += 4.0 * diff(t.adjacent);
    v += f64::from(t.centre_distance[1]) - f64::from(t.centre_distance[0]);
    v -= 0.6 * (f64::from(t.nearest) / f64::from(t.pieces[0].max(1)));
    v
}

/// The position's value to `side` (spec 7): for a finished game, `1 000 000 − turn` for a win, −50 for a
/// draw and `−1 000 000 + turn` for a loss, so that sooner wins and later losses score higher; otherwise
/// the score of its terms.
pub fn evaluate(rules: &Ruleset, s: &State, side: Side) -> f64 {
    let Some(outcome) = s.outcome() else { return score(&terms(rules, s, side)) };
    let turn = f64::from(s.turn());
    match outcome.winner {
        Some(winner) if winner == side => 1_000_000.0 - turn,
        Some(_) => -1_000_000.0 + turn,
        None => -50.0,
    }
}

fn owners(s: &State) -> Owners {
    let mut owners = [None; 256];
    for side in Side::BOTH {
        for p in s.pieces(side) {
            owners[usize::from(p.tile.index())] = Some(side);
        }
    }
    owners
}

/// The tiles next to one of `army`'s pieces.
fn next_to(board: &Board, army: &[Piece]) -> Near {
    let mut near = [false; 256];
    for p in army {
        for d in Dir::ALL {
            if let Some(n) = board.neighbour(p.tile, d) {
                near[usize::from(n.index())] = true;
            }
        }
    }
    near
}

/// The coordinates of `army`'s pieces in its order, and how many there are.
fn coordinates(board: &Board, army: &[Piece]) -> ([(i8, i8); MOST], usize) {
    let mut at = [(0, 0); MOST];
    let mut n = 0;
    for (slot, p) in at.iter_mut().zip(army) {
        *slot = board.coords(p.tile).unwrap_or_default();
        n += 1;
    }
    (at, n)
}

/// The number of steps between two tiles, from their axial coordinates.
fn steps((q1, r1): (i8, i8), (q2, r2): (i8, i8)) -> u8 {
    let (dq, dr) = (i16::from(q2) - i16::from(q1), i16::from(r2) - i16::from(r1));
    u8::try_from(dq.abs().max(dr.abs()).max((dq + dr).abs())).unwrap_or(u8::MAX)
}

/// Each side's pieces' distances to their nearest enemy piece, summed, Athens' first, from the pieces'
/// coordinates: the minimum of each row of the table of distances for Athens, and of each column for
/// Sparta. Both are 0 while either side has no pieces.
fn nearest(athens: &[(i8, i8)], sparta: &[(i8, i8)]) -> [u16; 2] {
    if athens.is_empty() || sparta.is_empty() {
        return [0, 0];
    }
    let mut rows = 0;
    let mut columns = [u8::MAX; MOST];
    for &a in athens {
        let mut row = u8::MAX;
        for (column, &e) in columns.iter_mut().zip(sparta) {
            let d = steps(a, e);
            row = row.min(d);
            *column = (*column).min(d);
        }
        rows += u16::from(row);
    }
    [rows, columns.iter().take(sparta.len()).map(|&d| u16::from(d)).sum()]
}

/// The piece's exposure (spec 7): its empty on-board tiles in slots 0 to 3, its sides and rear, that
/// stand next to an enemy piece, which `enemy` marks.
fn exposed(board: &Board, owners: &Owners, enemy: &Near, p: Piece) -> u8 {
    let mut exposed = 0;
    for slot in 0..4 {
        if let Some(t) = board.neighbour(p.tile, Dir::new(p.facing.index() + slot)) {
            let i = usize::from(t.index());
            exposed += u8::from(owners[i].is_none() && enemy[i]);
        }
    }
    exposed
}

/// The pair with its two halves swapped: a count from the other side's view.
fn swapped<T>([a, b]: [T; 2]) -> [T; 2] {
    [b, a]
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "the scores are pinned exactly (spec 11.1)")]
mod tests {
    use super::{Terms, evaluate, score, terms};
    use phalanx_core::{Params, Ruleset, Side, State};

    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";
    const CONCAVE: &str = "A M 1 0-0 AHe5NE4 AHf5NW4 SHe9S4";

    fn at(rules: &Ruleset, ppn: &str) -> State {
        rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"))
    }

    #[test]
    fn the_start() {
        // Walls: five in each front row and four behind. Nearest enemy: the front row's six pieces are 6
        // away, the back row's five 7 away. Everything else is even.
        let rules = Ruleset::default();
        let s = rules.initial();
        let even = Terms {
            pieces: [11, 11],
            health: [44, 44],
            walls: [9, 9],
            exposure: [0, 0],
            points: [0, 0],
            centre: 0,
            adjacent: [0, 0],
            centre_distance: [3, 3],
            nearest: 71,
        };
        for side in Side::BOTH {
            assert_eq!(terms(&rules, &s, side), even, "{side:?}");
            assert_eq!(evaluate(&rules, &s, side), -3.872_727_272_727_272, "{side:?}");
        }
    }

    #[test]
    fn the_worked_example() {
        let rules = Ruleset::default();
        let s = at(&rules, Q39);
        let athens = Terms {
            pieces: [6, 6],
            health: [23, 21],
            walls: [2, 1],
            exposure: [1, 3],
            points: [1, 2],
            centre: -1,
            adjacent: [2, 1],
            centre_distance: [1, 0],
            nearest: 12,
        };
        assert_eq!(terms(&rules, &s, Side::Athens), athens);
        assert_eq!(evaluate(&rules, &s, Side::Athens), -25.4);
        let sparta = Terms {
            pieces: [6, 6],
            health: [21, 23],
            walls: [1, 2],
            exposure: [3, 1],
            points: [2, 1],
            centre: 1,
            adjacent: [1, 2],
            centre_distance: [0, 1],
            nearest: 13,
        };
        assert_eq!(terms(&rules, &s, Side::Sparta), sparta);
        assert_eq!(evaluate(&rules, &s, Side::Sparta), 22.9);
    }

    #[test]
    fn walls_are_rules_v2_walls() {
        // Both turned in toward each other: a v2 wall, where v1's links needed the same facing.
        let rules = Ruleset::default();
        let s = at(&rules, CONCAVE);
        let athens = Terms {
            pieces: [2, 1],
            health: [8, 4],
            walls: [1, 0],
            exposure: [0, 0],
            points: [0, 0],
            centre: 1,
            adjacent: [1, 0],
            centre_distance: [0, 4],
            nearest: 9,
        };
        assert_eq!(terms(&rules, &s, Side::Athens), athens);
        assert_eq!(evaluate(&rules, &s, Side::Athens), 38.099_999_999_999_994);
        assert_eq!(terms(&rules, &s, Side::Sparta).nearest, 4);
        assert_eq!(evaluate(&rules, &s, Side::Sparta), -43.199_999_999_999_996);
    }

    #[test]
    fn finished_games() {
        let rules = Ruleset::default();
        let scores = |ppn: &str| Side::BOTH.map(|side| evaluate(&rules, &at(&rules, ppn), side));
        assert_eq!(scores("A E 7 0-0 AHe6S4 = A annihilation"), [999_993.0, -999_993.0]);
        assert_eq!(
            scores("A E 21 5-0 AHa2N4 AHe5N4 SHh8S4 SHi8SW4 = A centre"),
            [999_979.0, -999_979.0]
        );
        assert_eq!(scores("S E 120 1-1 AHa2N4 SHi9SW4 = D round-limit"), [-50.0, -50.0]);
    }

    #[test]
    fn the_score_adds_each_term_with_its_weight() {
        let one = |change: fn(&mut Terms)| {
            let mut t = Terms { pieces: [1, 1], ..Terms::default() };
            change(&mut t);
            score(&t)
        };
        assert_eq!(one(|_| ()), 0.0);
        assert_eq!(one(|t| t.pieces = [2, 1]), 20.0);
        assert_eq!(one(|t| t.health = [4, 1]), 3.0);
        assert_eq!(one(|t| t.walls = [3, 1]), 1.6);
        assert_eq!(one(|t| t.exposure = [2, 0]), -3.0);
        assert_eq!(one(|t| t.points = [1, 3]), -50.0);
        assert_eq!(one(|t| t.centre = -1), -8.0);
        assert_eq!(one(|t| t.adjacent = [2, 0]), 8.0);
        assert_eq!(one(|t| t.centre_distance = [1, 4]), 3.0);
        assert_eq!(one(|t| t.nearest = 5), -3.0, "0.6 a tile, averaged over my one piece");
    }

    #[test]
    fn exposure_counts_empty_sides_and_rear_next_to_an_enemy() {
        // e5 faces N: its sides are f5 and d5, its rear e4 and d4. f5 is next to the enemy on f6 and
        // counts; e4 is taken by a friend; d4 and d5 are next to no enemy. e5's front tile e6 is next to
        // f6 as well, but a front never counts. e4's own sides and rear are next to no enemy. Sparta's f6
        // faces S, and e6, its side, is next to e5.
        let rules = Ruleset::new(Params::default()).unwrap();
        let s = at(&rules, "A M 1 0-0 AHe4N4 AHe5N4 SHf6S4");
        assert_eq!(terms(&rules, &s, Side::Athens).exposure, [1, 1]);
        assert_eq!(terms(&rules, &s, Side::Sparta).exposure, [1, 1]);
    }
}
