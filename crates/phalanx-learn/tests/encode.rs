//! The network's view of a position (design-achilles-v0.1 1): each feature worked out by hand on small
//! positions, Sparta's half turn, the extras switch, the moves' slots, the picks' triples, the tables of
//! move geometry and displacements, and the law that every view is the same position seen from another
//! seat.
#![allow(clippy::float_cmp, reason = "every feature is a ratio the test computes the same way")]

use std::fmt::Write as _;

use phalanx_core::{Action, Facing, Ruleset, Side, State, Sym, Symmetric, Tile};
use phalanx_learn::encode::{
    Encoded, GLOBALS, Layout, PER_TILE, TILE_FEATURES, Triple, displacements, geometry, global,
    latest_win, slot, tile, triples, view,
};
use proptest::prelude::*;

fn rules() -> Ruleset {
    Ruleset::default()
}

fn at(ppn: &str) -> State {
    rules().parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"))
}

fn index(name: &str) -> usize {
    usize::from(rules().board().parse_tile(name).expect("a tile of the board").index())
}

/// The features of `name`'s tile.
fn row<'a>(encoded: &'a Encoded, name: &str) -> &'a [f32] {
    &encoded.tiles[index(name) * TILE_FEATURES..][..TILE_FEATURES]
}

/// A tile's features as a list of (feature, value) pairs for the features that are not 0.
fn set(features: &[f32]) -> Vec<(usize, f32)> {
    features.iter().copied().enumerate().filter(|&(_, v)| v != 0.0).collect()
}

/// An empty tile's features: on the board, and the centre flag on the centre.
fn empty(centre: bool) -> Vec<(usize, f32)> {
    let mut features = Vec::new();
    if centre {
        features.push((tile::CENTRE, 1.0));
    }
    features.push((tile::ON_BOARD, 1.0));
    features
}

/// Checks that every tile but those in `pieces` is empty.
fn others_empty(encoded: &Encoded, pieces: &[&str]) {
    let board = rules().board().clone();
    for t in board.tiles() {
        let name = board.name(t).to_string();
        if !pieces.contains(&name.as_str()) {
            assert_eq!(set(row(encoded, &name)), empty(t == board.centre()), "{name}");
        }
    }
}

/// Athens' e5, on the centre, and Sparta's e6 face each other: each strikes the other's front.
const FACE_OFF: &str = "A M 5 1-0 AHe5N4 SHe6S3*";

#[test]
fn the_layout_of_the_standard_board() {
    let layout = Layout::of(rules().board());
    assert_eq!(layout, Layout { tiles: 61, slots: 6_954, displacements: 218 });
    assert_eq!((TILE_FEATURES, GLOBALS, PER_TILE), (26, 13, 114));
    assert_eq!(latest_win(&rules()), 0.988, "1 − 120 / 10,000");
}

#[test]
fn a_face_off_as_athens_sees_it() {
    // Athens acts, so the view is the board as it stands. e5 strikes at 4 half-points: its 2 and the
    // centre's 2, which is ATTACK 2 of a most of 6 × 1 + 2 = 8. It lands on e6's front, armor 1, for 1
    // damage; e6 strikes at 2 against e5's front armor 1, for none.
    let s = at(FACE_OFF);
    let encoded = Encoded::new(&rules(), &s, view(&s, Sym::IDENTITY), true);
    assert_eq!(
        set(row(&encoded, "e5")),
        [
            (0, 1.0),
            (tile::HEALTH[0], 1.0),
            (tile::CENTRE, 1.0),
            (tile::ON_BOARD, 1.0),
            (tile::ATTACK[0], 0.25)
        ]
    );
    assert_eq!(
        set(row(&encoded, "e6")),
        [
            (tile::FACING[1] + 3, 1.0),
            (tile::HEALTH[1], 0.75),
            (tile::ON_BOARD, 1.0),
            (tile::UNSTEPPED[1], 1.0),
            (tile::DAMAGE_CERTAIN, 0.25),
            (tile::DAMAGE_MOST, 0.25),
        ]
    );
    others_empty(&encoded, &["e5", "e6"]);
    let mut want = [0.0; GLOBALS];
    want[global::POINTS[0]] = 1.0 / 5.0;
    want[global::TURN] = 5.0 / 120.0;
    want[global::CONTESTED[0]] = 1.0;
    want[global::PIECES[0]] = 1.0 / 11.0;
    want[global::PIECES[1]] = 1.0 / 11.0;
    want[global::TOTAL_HEALTH[0]] = 4.0 / 44.0;
    want[global::TOTAL_HEALTH[1]] = 3.0 / 44.0;
    want[global::ATHENS] = 1.0;
    assert_eq!(encoded.globals, want);
}

#[test]
fn sparta_sees_the_board_turned_half_a_turn() {
    // The same pieces with Sparta to act: the half turn takes e6 to e4 and turns both pieces around, so
    // Sparta's piece faces N on e4 as its own, and Athens' faces S on e5 as the other side's.
    let s = at("S M 6 1-0 AHe5N4 SHe6S3*");
    assert_eq!(view(&s, Sym::IDENTITY), Sym::ROT180);
    let encoded = Encoded::new(&rules(), &s, view(&s, Sym::IDENTITY), true);
    assert_eq!(
        set(row(&encoded, "e4")),
        [
            (tile::FACING[0], 1.0),
            (tile::HEALTH[0], 0.75),
            (tile::ON_BOARD, 1.0),
            (tile::UNSTEPPED[0], 1.0),
            (tile::DAMAGE_CERTAIN, 0.25),
            (tile::DAMAGE_MOST, 0.25),
        ]
    );
    assert_eq!(
        set(row(&encoded, "e5")),
        [
            (tile::FACING[1] + 3, 1.0),
            (tile::HEALTH[1], 1.0),
            (tile::CENTRE, 1.0),
            (tile::ON_BOARD, 1.0),
            (tile::ATTACK[1], 0.25),
        ]
    );
    others_empty(&encoded, &["e4", "e5"]);
    let mut want = [0.0; GLOBALS];
    want[global::POINTS[1]] = 1.0 / 5.0;
    want[global::TURN] = 6.0 / 120.0;
    want[global::CONTESTED[1]] = 1.0;
    want[global::PIECES[0]] = 1.0 / 11.0;
    want[global::PIECES[1]] = 1.0 / 11.0;
    want[global::TOTAL_HEALTH[0]] = 3.0 / 44.0;
    want[global::TOTAL_HEALTH[1]] = 4.0 / 44.0;
    assert_eq!(encoded.globals, want, "and the side flag is 0");
}

/// Q39 after g5-g6:NW, the combat pending (spec 3.9): Athens' g6 picks f6 or g7, Sparta's e5 picks e4
/// or d4.
const Q39_JOINT: &str = "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

#[test]
fn strikers_that_pick_and_the_pending_picks() {
    let s = at(Q39_JOINT);
    let encoded = Encoded::new(&rules(), &s, Sym::IDENTITY, true);
    assert_eq!(row(&encoded, "g6")[tile::CHOOSER[0]], 1.0);
    assert_eq!(row(&encoded, "e5")[tile::CHOOSER[1]], 1.0);
    let choosers: usize = rules()
        .board()
        .tiles()
        .map(|t| {
            let features =
                &encoded.tiles[usize::from(t.index()) * TILE_FEATURES..][..TILE_FEATURES];
            tile::CHOOSER.iter().filter(|&&f| features[f] == 1.0).count()
        })
        .sum();
    assert_eq!(choosers, 2, "only g6 and e5 pick");
    assert_eq!(encoded.globals[global::PICKS], 1.0);
    // Each side's choosers as triples: the striker, then its front-left and front-right enemies.
    let mut athens: Vec<Triple> = Vec::new();
    triples(&rules(), &s, Side::Athens, Sym::IDENTITY, &mut athens);
    assert_eq!(athens, [[40, 39, 47]], "g6, then f6 and g7");
    let mut sparta = vec![[1, 2, 3]];
    triples(&rules(), &s, Side::Sparta, Sym::IDENTITY, &mut sparta);
    assert_eq!(sparta, [[1, 2, 3], [30, 22, 21]], "appended: e5, then e4 and d4");
    assert_eq!([index("g6"), index("f6"), index("g7")], [40, 39, 47]);
    assert_eq!([index("e5"), index("e4"), index("d4")], [30, 22, 21]);
}

#[test]
fn a_mirrored_triple_keeps_its_targets_in_the_bits_order() {
    // The mirror takes g6 to d6, f6 to e6 and g7 to e7. There e7 is d6's front-left enemy, but the triple
    // still names f6's image first, since bit value 0 still sends g6 at f6.
    let s = at(Q39_JOINT);
    let mut athens = Vec::new();
    triples(&rules(), &s, Side::Athens, Sym::MIRROR, &mut athens);
    assert_eq!(athens, [[37, 38, 45]]);
    assert_eq!([index("d6"), index("e6"), index("e7")], [37, 38, 45]);
}

#[test]
fn walls_and_support() {
    // d4 and e4, both facing N, form a wall: each has one partnered flank, front armor 1 of a most of 2.
    // d3 stands in both their rear tiles and has both in front: each has one supporter, an attack of ½,
    // 1 half-point of 8.
    let s = at("A M 9 0-0 AHd3N4 AHd4N4 AHe4N4 SHe8S4");
    let encoded = Encoded::new(&rules(), &s, Sym::IDENTITY, true);
    let braced = [
        (tile::FACING[0], 1.0),
        (tile::HEALTH[0], 1.0),
        (tile::ON_BOARD, 1.0),
        (tile::BREADTH[0], 0.5),
        (tile::ATTACK[0], 0.125),
    ];
    assert_eq!(set(row(&encoded, "d4")), braced);
    assert_eq!(set(row(&encoded, "e4")), braced);
    assert_eq!(set(row(&encoded, "d3")), [(0, 1.0), (tile::HEALTH[0], 1.0), (tile::ON_BOARD, 1.0)]);
    assert_eq!(
        set(row(&encoded, "e8")),
        [(tile::FACING[1] + 3, 1.0), (tile::HEALTH[1], 1.0), (tile::ON_BOARD, 1.0)]
    );
    others_empty(&encoded, &["d3", "d4", "e4", "e8"]);
    assert_eq!(encoded.globals[global::PIECES[0]], 3.0 / 11.0);
    assert_eq!(encoded.globals[global::TOTAL_HEALTH[0]], 12.0 / 44.0);
    assert_eq!(
        set(&encoded.globals),
        [
            (2, 9.0 / 120.0),
            (8, 3.0 / 11.0),
            (9, 1.0 / 11.0),
            (10, 12.0 / 44.0),
            (11, 4.0 / 44.0),
            (12, 1.0)
        ]
    );
}

#[test]
fn a_held_centre() {
    // Athens' e5 with no enemy next to it holds the centre.
    let s = at("A M 7 2-0 AHe5N4 SHe8S4");
    let encoded = Encoded::new(&rules(), &s, Sym::IDENTITY, true);
    assert_eq!(encoded.globals[global::HELD[0]], 1.0);
    assert_eq!(encoded.globals[global::CONTESTED[0]], 0.0);
    let theirs = at("S M 8 2-0 AHe5N4 SHe8S4");
    let encoded = Encoded::new(&rules(), &theirs, view(&theirs, Sym::IDENTITY), true);
    assert_eq!(encoded.globals[global::HELD[1]], 1.0, "Athens holds it, seen from Sparta");
}

#[test]
fn the_extras_switch_off_to_zero() {
    for ppn in [FACE_OFF, Q39_JOINT, "A M 9 0-0 AHd3N4 AHd4N4 AHe4N4 SHe8S4"] {
        let s = at(ppn);
        let v = view(&s, Sym::new(2, true));
        let with = Encoded::new(&rules(), &s, v, true);
        let without = Encoded::new(&rules(), &s, v, false);
        for (a, b) in with.tiles.chunks(TILE_FEATURES).zip(without.tiles.chunks(TILE_FEATURES)) {
            for (f, (&on, &off)) in a.iter().zip(b).enumerate() {
                let want = if tile::EXTRAS.contains(&f) { 0.0 } else { on };
                assert_eq!(off, want, "{ppn}: feature {f}");
            }
        }
        for (g, (&on, &off)) in with.globals.iter().zip(&without.globals).enumerate() {
            let want = if global::EXTRAS.contains(&g) { 0.0 } else { on };
            assert_eq!(off, want, "{ppn}: number {g}");
        }
        assert!(
            with.tiles.iter().zip(&without.tiles).any(|(a, b)| a != b),
            "{ppn}: extras are set"
        );
    }
}

#[test]
fn a_moves_slot_is_its_index_in_the_view() {
    // Athens' view is the board: g5-g6:NW is g5's step up-left, facing NW.
    let rules = rules();
    let board = rules.board();
    let q39 = at(
        "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3",
    );
    let g5_g6: Action = rules.parse("g5-g6:NW").expect("an action");
    assert_eq!(slot(board, g5_g6, view(&q39, Sym::IDENTITY)), g5_g6.index());
    // Sparta's e8-e7:S turned half a turn is e2-e3:N: e2 is tile 9, a step in direction 4 is slot 5, and
    // N is facing 0, so 9 × 114 + 5 × 6 = 1,056.
    let sparta = at("S M 2 0-0 AHe2N4 SHe8S4*");
    let e8_e7: Action = rules.parse("e8-e7:S").expect("an action");
    assert_eq!(e8_e7.index(), 5_829, "51 × 114 + 2 × 6 + 3");
    assert_eq!(slot(board, e8_e7, view(&sparta, Sym::IDENTITY)), 1_056);
    assert_eq!(e8_e7.perspective_index(board, Side::Sparta), 1_056);
}

#[test]
fn the_move_geometry() {
    let board = rules().board().clone();
    let table = geometry(&board);
    assert_eq!(table.len(), 6_954);
    // e5 is tile 30: slot 0 turns it, slot 1 steps east to f5, slot 7 strides to g5.
    assert_eq!(table[30 * 114], (30, Some(30), 0));
    assert_eq!(table[30 * 114 + 6 + 2], (30, Some(31), 2), "e5-f5:SE");
    assert_eq!(table[30 * 114 + 7 * 6 + 5], (30, Some(32), 5), "e5-g5:NW");
    assert_eq!(table[12], (0, None, 0), "a1 has no tile down-right of it, in direction 1");
    assert_eq!(table[6_953], (60, None, 5), "i9 has no tile two away at bearing 11");
    for (i, &(start, end, facing)) in table.iter().enumerate() {
        let action =
            Action::from_index(&board, u16::try_from(i).expect("a slot")).expect("an action");
        assert_eq!(usize::from(start), i / 114);
        assert_eq!(usize::from(facing), i % 6);
        assert_eq!(end, action.to(&board).map(Tile::index));
        if (i % 114) / 6 == 0 {
            assert_eq!(end, Some(start), "a turn stays");
        }
    }
    // Counted from the coordinates alone: each tile's turn, and each tile one or two away, six facings
    // each.
    let coords: Vec<(i8, i8)> = board.tiles().filter_map(|t| board.coords(t)).collect();
    let distance = |(q1, r1): (i8, i8), (q2, r2): (i8, i8)| {
        let (dq, dr) = (q2 - q1, r2 - r1);
        dq.abs().max(dr.abs()).max((dq + dr).abs())
    };
    let reached: usize = coords
        .iter()
        .map(|&a| 1 + coords.iter().filter(|&&b| (1..=2).contains(&distance(a, b))).count())
        .sum();
    assert_eq!(table.iter().filter(|(_, end, _)| end.is_some()).count(), 6 * reached);
}

#[test]
fn the_displacements() {
    let board = rules().board().clone();
    let (table, ids) = displacements(&board);
    assert_eq!(ids, 218);
    assert_eq!(table.len(), 62 * 62);
    let at = |i: usize, j: usize| table[i * 62 + j];
    // Rows dr = −8 to −1 hold 100 offsets, so (0, 0) is the ninth of row 0's seventeen: id 108. (0, 1) is
    // the ninth of row 1, which starts at 117; (0, −1) the eighth of row −1, which starts at 84.
    for i in 0..61 {
        assert_eq!(at(i, i), 108, "no offset");
        assert_eq!(at(i, 61), 217, "to the whole-board token");
        assert_eq!(at(61, i), 217, "from it");
    }
    assert_eq!(at(61, 61), 217);
    assert_eq!(at(index("e5"), index("f5")), 109, "(1, 0)");
    assert_eq!(at(index("e5"), index("d5")), 107, "(−1, 0)");
    assert_eq!(at(index("e5"), index("e4")), 125, "(0, 1)");
    assert_eq!(at(index("e4"), index("e5")), 91, "(0, −1)");
    // Opposite offsets sum to 216, and all 217 offsets occur between some two tiles.
    let mut seen = std::collections::BTreeSet::new();
    for i in 0..61 {
        for j in 0..61 {
            assert_eq!(at(i, j) + at(j, i), 216, "{i} and {j}");
            seen.insert(at(i, j));
        }
    }
    assert_eq!(seen.len(), 217);
    assert_eq!(seen.last(), Some(&216));
    // Two pairs share an id exactly when they have the same offset.
    let coords = |i: usize| board.coords(board.tile_at(u8::try_from(i).unwrap()).unwrap()).unwrap();
    for (i, j, k, l) in [(0, 1, 30, 31), (5, 11, 29, 36), (0, 60, 0, 60), (26, 34, 26, 34)] {
        let offset = |a: usize, b: usize| {
            let ((qa, ra), (qb, rb)) = (coords(a), coords(b));
            (qb - qa, rb - ra)
        };
        assert_eq!(at(i, j) == at(k, l), offset(i, j) == offset(k, l), "{i}-{j} and {k}-{l}");
    }
    // The other boards: radius 2 has 19 tiles, offsets within 4: 61 of them, and the whole-board id.
    let small = Ruleset::new(phalanx_core::Params {
        radius: 2,
        pieces_per_side: 3,
        start_row: 2,
        ..phalanx_core::Params::default()
    })
    .expect("a valid ruleset");
    let (table, ids) = displacements(small.board());
    assert_eq!((table.len(), ids), (20 * 20, 62));
    assert_eq!(Layout::of(small.board()).displacements, 62);
}

/// A position under the default rules, written as PPN: `tiles` in canonical order are split between the
/// sides at `split`, and each piece takes its facing, health and whether it has stepped from `looks`.
fn position(
    tiles: &[u8],
    split: usize,
    looks: &[(u8, u8, bool)],
    turn: u16,
    combat: bool,
) -> State {
    let rules = rules();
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
    /// A position awaiting an action or with its combat pending: 1 to 11 pieces a side on distinct tiles.
    fn arb_position()(
        tiles in proptest::collection::btree_set(0u8..61, 2..=22)
            .prop_map(|tiles| tiles.into_iter().collect::<Vec<u8>>())
            .prop_shuffle(),
        split_seed in any::<usize>(),
        looks in proptest::collection::vec((0u8..6, 1u8..=4, any::<bool>()), 22),
        turn in 1u16..=120,
        combat in any::<bool>(),
    ) -> State {
        let n = tiles.len();
        let (low, high) = (n.saturating_sub(11).max(1), 11.min(n - 1));
        position(&tiles, low + split_seed % (high - low + 1), &looks, turn, combat)
    }
}

/// A tile's features in view `v0`, as they read in the view that follows it by `h`: the facings turned
/// by `h`, and every other feature as it is.
fn turned(features: &[f32], h: Sym) -> Vec<f32> {
    let mut out = features.to_vec();
    for base in tile::FACING {
        for f in Facing::ALL {
            out[base + usize::from(h.facing(f).index())] = features[base + usize::from(f.index())];
        }
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Every view shows the same position from another seat: the tile that `h` takes a tile to holds its
    /// features with the facings turned by `h`, and the whole-board numbers are the same. So the extras,
    /// which the rules compute on the mapped position, are the mapped extras.
    #[test]
    fn every_view_is_the_position_seen_from_another_seat(s in arb_position(), g in 0usize..12, extras in any::<bool>()) {
        let rules = rules();
        let board = rules.board();
        let v0 = view(&s, Sym::IDENTITY);
        let v = view(&s, Sym::ALL[g]);
        let h = v0.inverse().then(v);
        let first = Encoded::new(&rules, &s, v0, extras);
        let second = Encoded::new(&rules, &s, v, extras);
        prop_assert_eq!(first.globals, second.globals);
        // Not a constant encoding: every tile is on the board, and each piece shows its facing.
        let pieces = s.pieces(Side::Athens).len() + s.pieces(Side::Sparta).len();
        let facings: usize = first.tiles.chunks(TILE_FEATURES).map(|row| row[..12].iter().filter(|&&x| x == 1.0).count()).sum();
        prop_assert_eq!(facings, pieces);
        prop_assert!(first.tiles.chunks(TILE_FEATURES).all(|row| row[tile::ON_BOARD] == 1.0));
        for t in board.tiles() {
            let at = |e: &Encoded, u: Tile| e.tiles[usize::from(u.index()) * TILE_FEATURES..][..TILE_FEATURES].to_vec();
            prop_assert_eq!(at(&second, t.map(h, board)), turned(&at(&first, t), h));
        }
    }

    /// Without augmentation a move's slot is the core's perspective index, and the view's slots of a
    /// position's legal actions are distinct.
    #[test]
    fn slots_are_perspective_indices(s in arb_position(), g in 0usize..12) {
        let rules = rules();
        let board = rules.board();
        let mut slots = std::collections::BTreeSet::new();
        for action in rules.legal_actions(&s) {
            prop_assert_eq!(slot(board, action, view(&s, Sym::IDENTITY)), action.perspective_index(board, s.to_act()));
            prop_assert!(slots.insert(slot(board, action, view(&s, Sym::ALL[g]))));
        }
    }

    /// A pick's triple under any view is its striker's and targets' tiles, mapped.
    #[test]
    fn triples_are_the_choosers_mapped(s in arb_position(), g in 0usize..12) {
        let rules = rules();
        let board = rules.board();
        let v = view(&s, Sym::ALL[g]);
        for side in Side::BOTH {
            let mut plain = Vec::new();
            triples(&rules, &s, side, Sym::IDENTITY, &mut plain);
            let mut seen = Vec::new();
            triples(&rules, &s, side, v, &mut seen);
            prop_assert_eq!(plain.len(), rules.strikers(&s).choosers(side).count());
            let mapped: Vec<Triple> = plain
                .iter()
                .map(|&t| t.map(|i| board.tile_at(i).expect("a tile").map(v, board).index()))
                .collect();
            prop_assert_eq!(seen, mapped);
        }
    }
}
