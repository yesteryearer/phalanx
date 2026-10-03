//! The sample store (design-achilles-v0.1 M4, 4.3, 4.4): the window's growth, each stored position's
//! targets worked out by hand on two short games of the small board, training rows that match the
//! encoding, and augmentation that keeps every target on its move, tile and striker.
#![allow(clippy::float_cmp, reason = "the targets are exact fractions computed the same way")]

use phalanx_core::{Action, Outcome, Params, Reason, Ruleset, Side, State, Sym, Symmetric};
use phalanx_learn::encode::{Encoded, GLOBALS, TILE_FEATURES, slot, view};
use phalanx_learn::record::{Decision, GameRecord, Lesson, RecordError, Sample};
use phalanx_learn::store::{SampleStore, Window, marginals};

/// The small board: radius 2, three pieces a side, and one point wins.
fn small() -> Ruleset {
    Ruleset::new(Params {
        radius: 2,
        pieces_per_side: 3,
        start_row: 2,
        points_to_win: 1,
        ..Params::default()
    })
    .expect("a valid ruleset")
}

fn act(text: &str) -> Action {
    small().parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// Athens strides onto the centre, Sparta turns e5 away, and Athens scores her point at the start of
/// turn 3. Each move is a lesson.
fn quick_win() -> GameRecord {
    GameRecord {
        seed: 9,
        decisions: vec![Decision::Action(act("b1-c3:N")), Decision::Action(act("e5:SW"))],
        samples: vec![
            Sample {
                ply: 0,
                value: 0.125,
                lesson: Lesson::Move(vec![(act("b1-c3:N"), 3), (act("a1:NE"), 1)]),
            },
            Sample {
                ply: 1,
                value: -0.25,
                lesson: Lesson::Move(vec![(act("e5:SW"), 2), (act("c5-c4:S"), 2)]),
            },
        ],
        outcome: Outcome { winner: Some(Side::Athens), reason: Reason::Centre },
        turns: 3,
        would_resign: None,
    }
}

/// Athens takes the centre; Sparta steps c5 to c4 and d5 to d4 around a turn of Athens' a1, and c4 takes
/// a point from c3 each combat. Then c3 has enemies on both front tiles and picks: c4, its front-left,
/// with option 0. The game goes on past the record, which ends there with Athens resigned.
fn fight() -> GameRecord {
    GameRecord {
        seed: 3,
        decisions: vec![
            Decision::Action(act("b1-c3:N")),
            Decision::Action(act("c5-c4:S")),
            Decision::Action(act("a1:NE")),
            Decision::Action(act("d5-d4:S")),
            Decision::Picks([0, 0]),
        ],
        samples: vec![
            Sample {
                ply: 4,
                value: 0.0,
                lesson: Lesson::Pick { side: Side::Athens, visits: vec![5, 3] },
            },
            Sample { ply: 4, value: 0.0, lesson: Lesson::Blind([vec![0.3, 0.7], vec![1.0]]) },
        ],
        outcome: Outcome { winner: Some(Side::Sparta), reason: Reason::Resignation },
        turns: 5,
        would_resign: None,
    }
}

fn store() -> SampleStore {
    SampleStore::new(small(), Window::baseline(), 1)
}

fn tile(name: &str) -> usize {
    usize::from(small().board().parse_tile(name).expect("a tile of the small board").index())
}

#[test]
fn the_window_grows_as_katago_s_does() {
    // From 50,000 positions the window lags: 50,000 · (1 + 0.4 · (2^0.75 − 1) / 0.75) = 68,181 of 100,000.
    let window = Window::baseline();
    assert_eq!(window, Window { start: 50_000, alpha: 0.75, beta: 0.4, most: 2_000_000 });
    for (total, size) in [
        (0, 0),
        (49_999, 49_999),
        (50_000, 50_000),
        (50_001, 50_000),
        (100_000, 68_181),
        (1_000_000, 275_531),
        (100_000_000, 2_000_000),
    ] {
        assert_eq!(window.size(total), size, "after {total}");
    }
    let tiny = Window { start: 10, alpha: 0.75, beta: 0.4, most: 15 };
    let sizes: Vec<usize> = [5, 10, 11, 20, 40, 1_000].iter().map(|&n| tiny.size(n)).collect();
    assert_eq!(sizes, [5, 10, 10, 13, 15, 15]);
}

#[test]
fn a_games_positions_and_their_targets() {
    let mut store = store();
    assert_eq!(store.add(&quick_win()), Ok(2));
    assert_eq!((store.len(), store.total(), store.games()), (2, 2, 1));
    let first = store.get(0).expect("the first position");
    assert_eq!(
        small().show(&first.state).to_string(),
        "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* SHc5S4* SHd5S4* SHe5S4*"
    );
    assert_eq!((first.winner, first.by_rules, first.turns), (Some(Side::Athens), true, 3));
    assert_eq!((first.points, first.pieces), ([1, 0], [3, 3]));
    assert_eq!(first.survivors.len(), 6);
    assert!(first.survivors.iter().all(|&(_, alive)| alive));
    assert_eq!(first.reply, Some(act("e5:SW")), "Sparta's answer");
    let second = store.get(1).expect("the second position");
    assert_eq!(second.state.to_act(), Side::Sparta);
    assert_eq!(second.reply, None, "the game ended before Athens moved again");
    assert!(store.get(2).is_none());
}

#[test]
fn training_rows_worked_by_hand() {
    let rules = small();
    let mut store = store();
    store.add(&quick_win()).expect("a legal game");
    let batch = store.batch_of(&[(0, Sym::IDENTITY), (1, Sym::IDENTITY)], true);
    assert_eq!(batch.rows, 2);
    // Each row's inputs are the encoding of its position in its side's view.
    for (row, index) in [0, 1].into_iter().enumerate() {
        let s = store.get(index).expect("a position").state;
        let encoded = Encoded::new(&rules, &s, view(&s, Sym::IDENTITY), true);
        assert_eq!(
            batch.tiles[row * 19 * TILE_FEATURES..][..19 * TILE_FEATURES],
            encoded.tiles[..]
        );
        assert_eq!(batch.globals[row * GLOBALS..][..GLOBALS], encoded.globals[..]);
    }
    assert_eq!(batch.kind, [0, 0]);
    assert_eq!(batch.value, [0, 2], "Athens won: a win for the first row, a loss for Sparta's");
    // Row 0, Athens' view: b1-c3:N is b1's stride to bearing 9, 1 × 114 + 16 × 6 = 210, and a1:NE is 1.
    // Row 1, Sparta's view: e5:SW turns to a1:NE, 1, and c5-c4:S to c1-c2:N, 2 × 114 + 5 × 6 = 258.
    assert_eq!(batch.move_slots, [210, 1, 1, 258]);
    assert_eq!(batch.move_rows, [0, 0, 1, 1]);
    assert_eq!(batch.move_targets, [0.75, 0.25, 0.5, 0.5]);
    assert!(batch.picks.is_empty() && batch.pick_rows.is_empty() && batch.pick_targets.is_empty());
    assert_eq!(batch.by_rules, [1.0, 1.0]);
    assert_eq!(batch.points, [1, 0, 0, 1], "own then the other side's");
    assert_eq!(batch.pieces, [3, 3, 3, 3]);
    assert_eq!(batch.turns_left, [2.0 / 120.0, 1.0 / 120.0]);
    // Every piece survives. In Sparta's view the half turn takes a1, c1 and c3 to e5, c5 and c3, and c5,
    // d5 and e5 to c1, b1 and a1.
    let on = |names: &[&str]| {
        let mut tiles = vec![0.0; 19];
        for name in names {
            tiles[tile(name)] = 1.0;
        }
        tiles
    };
    let first = on(&["a1", "b1", "c1", "c5", "d5", "e5"]);
    let second = on(&["e5", "c5", "c3", "c1", "b1", "a1"]);
    assert_eq!(batch.survival, [first.clone(), second.clone()].concat());
    assert_eq!(batch.survival_mask, [first, second].concat());
    // e5:SW in Athens' view is e5 (18), a turn to SW: 18 × 114 + 4 = 2,056.
    assert_eq!(batch.reply, [2_056, -1]);
}

#[test]
fn an_improved_lesson_is_the_target_itself() {
    // The same two moves as quick_win, as the Gumbel rules record them: the improved policy, not the
    // visit shares, is the target (design-gumbel M5).
    let mut record = quick_win();
    record.samples[0].lesson =
        Lesson::Improved(vec![(act("b1-c3:N"), 3, 0.9), (act("a1:NE"), 1, 0.1)]);
    record.samples[1].lesson =
        Lesson::Improved(vec![(act("e5:SW"), 2, 0.5), (act("c5-c4:S"), 2, 0.5)]);
    let mut moves = store();
    assert_eq!(moves.add(&record), Ok(2));
    let batch = moves.batch_of(&[(0, Sym::IDENTITY), (1, Sym::IDENTITY)], true);
    assert_eq!(batch.kind, [0, 0]);
    assert_eq!(batch.move_slots, [210, 1, 1, 258]);
    assert_eq!(batch.move_rows, [0, 0, 1, 1]);
    assert_eq!(batch.move_targets, [0.9, 0.1, 0.5, 0.5]);
    assert_eq!(moves.get(0).expect("the first position").reply, Some(act("e5:SW")));
    assert_eq!(batch.reply, [2_056, -1]);
    // An improved pick: the strikers' chances come from the improved probabilities, not the visits.
    let mut record = fight();
    record.samples[0].lesson =
        Lesson::PickImproved { side: Side::Athens, visits: vec![5, 3], target: vec![0.4, 0.6] };
    let mut picks = store();
    assert_eq!(picks.add(&record), Ok(2));
    let batch = picks.batch_of(&[(0, Sym::IDENTITY)], true);
    assert_eq!(batch.kind, [1]);
    assert_eq!(batch.picks, [[9, 5, 4]]);
    assert_eq!(batch.pick_targets, [0.4], "c3's chance of c4 is its improved probability");
    assert!(batch.move_slots.is_empty());
    // An improved lesson at a combat, or an improved pick at a move, does not fit.
    let mut wrong = quick_win();
    wrong.samples[0].lesson =
        Lesson::PickImproved { side: Side::Athens, visits: vec![1, 1], target: vec![0.5, 0.5] };
    assert_eq!(store().add(&wrong), Err(RecordError::Malformed("lesson")));
    let mut wrong = fight();
    wrong.samples[0].lesson = Lesson::Improved(vec![(act("a1:NE"), 1, 1.0)]);
    assert_eq!(store().add(&wrong), Err(RecordError::Malformed("lesson")));
}

#[test]
fn a_pick_teaches_each_strikers_chance() {
    let rules = small();
    let mut store = store();
    assert_eq!(store.add(&fight()), Ok(2));
    let s = store.get(0).expect("the pick").state;
    assert_eq!(
        rules.show(&s).to_string(),
        "S C 4 0-0 AHa1NE4* AHc1N4* AHc3N4 SHc4S2 SHd4S4 SHe5S4*"
    );
    let stored = store.get(0).expect("the pick");
    assert!(!stored.by_rules, "Athens resigned");
    assert_eq!(stored.winner, Some(Side::Sparta));
    // Sparta acts, so the view is turned half a turn: c3 stays, c4 goes to c2 and d4 to b2. c3 sends
    // 5 of its 8 visits at c4, its first target.
    let batch = store.batch_of(&[(0, Sym::IDENTITY), (1, Sym::IDENTITY)], true);
    assert_eq!(batch.kind, [1, 2]);
    assert_eq!(batch.picks, [[9, 5, 4], [9, 5, 4]]);
    assert_eq!([tile("c3"), tile("c2"), tile("b2")], [9, 5, 4]);
    assert_eq!(batch.pick_rows, [0, 1]);
    assert_eq!(batch.pick_targets, [0.625, 0.3], "5 of 8, and Athens' mix gives c4 0.3");
    assert_eq!(batch.value, [0, 0], "the side to act, Sparta, won");
    assert_eq!(batch.by_rules, [0.0, 0.0]);
    assert!(batch.move_slots.is_empty());
    assert_eq!(batch.reply, [-1, -1]);
}

#[test]
fn several_strikers_share_their_sides_options() {
    // Two choosers: bit 0 is the first's, bit 1 the second's. Visits 3, 1, 4 and 0: the first chooser's
    // first target has options 0 and 2, 7 of 8; the second's has options 0 and 1, 4 of 8.
    assert_eq!(marginals(&[3.0, 1.0, 4.0, 0.0], 2), Some(vec![0.875, 0.5]));
    assert_eq!(marginals(&[0.25, 0.75], 1), Some(vec![0.25]));
    assert_eq!(marginals(&[1.0], 0), Some(Vec::new()), "a side without choosers");
    assert_eq!(marginals(&[1.0, 1.0, 1.0], 2), None, "not 2^k options");
    assert_eq!(marginals(&[1.0, 1.0], 2), None);
    assert_eq!(marginals(&[0.0, 0.0], 1), None, "no weight");
}

#[test]
fn records_that_do_not_fit_are_refused_whole() {
    let mut store = store();
    let mut past = quick_win();
    past.samples[1].ply = 3;
    assert_eq!(store.add(&past), Err(RecordError::Malformed("ply")));
    let mut wrong = quick_win();
    wrong.samples[0].lesson = Lesson::Pick { side: Side::Athens, visits: vec![1, 1] };
    assert_eq!(store.add(&wrong), Err(RecordError::Malformed("lesson")), "a pick at a move");
    let mut illegal = quick_win();
    illegal.decisions[1] = Decision::Picks([0, 0]);
    assert_eq!(store.add(&illegal), Err(RecordError::Illegal(1)));
    assert_eq!((store.len(), store.total(), store.games()), (0, 0, 0), "nothing was added");
}

#[test]
fn the_window_drops_the_oldest() {
    // A window from 3 positions, at most 3: after four games of two positions it holds the last three.
    let window = Window { start: 3, alpha: 0.75, beta: 0.4, most: 3 };
    let mut store = SampleStore::new(small(), window, 1);
    for _ in 0..4 {
        store.add(&quick_win()).expect("a legal game");
    }
    assert_eq!((store.total(), store.games(), store.len()), (8, 4, 3));
    let sides: Vec<Side> =
        (0..3).map(|i| store.get(i).expect("a position").state.to_act()).collect();
    assert_eq!(
        sides,
        [Side::Sparta, Side::Athens, Side::Sparta],
        "the third game's last, then the fourth's"
    );
    // Uncapped, 8 positions keep 3 · (1 + 0.4 · ((8/3)^0.75 − 1) / 0.75) = 4.74, so 4.
    assert_eq!(Window { most: 100, ..window }.size(8), 4);
    assert_eq!(Window { most: 100, ..window }.size(4), 3);
}

#[test]
fn batches_are_drawn_with_the_stores_generator() {
    let mut store = store();
    store.add(&quick_win()).expect("a legal game");
    store.add(&fight()).expect("a legal game");
    assert_eq!(store.batch(0, true, true).rows, 0);
    let state = store.rng_state();
    let first = store.batch(16, true, true);
    assert_eq!(first.rows, 16);
    store.set_rng_state(state);
    assert_eq!(store.batch(16, true, true), first, "the saved state draws the same batch");
    let without = store.batch(16, false, true);
    assert_eq!(without.rows, 16);
    assert!(
        SampleStore::new(small(), Window::baseline(), 1).batch(4, true, true).rows == 0,
        "an empty window"
    );
}

#[test]
fn augmentation_keeps_every_target_on_its_move_tile_and_striker() {
    let rules = small();
    let board = rules.board();
    let mut store = store();
    store.add(&quick_win()).expect("a legal game");
    store.add(&fight()).expect("a legal game");
    assert_eq!(store.len(), 4, "two moves, a pick and a blind pick");
    for index in 0..store.len() {
        let stored = store.get(index).expect("a position").clone();
        let s = stored.state;
        let plain = store.batch_of(&[(index, Sym::IDENTITY)], true);
        for g in Sym::ALL {
            let v = view(&s, g);
            let back = v.inverse();
            let batch = store.batch_of(&[(index, g)], true);
            assert_eq!(batch.tiles, Encoded::new(&rules, &s, v, true).tiles, "{g:?}");
            assert_eq!(batch.value, plain.value);
            assert_eq!(batch.move_targets, plain.move_targets, "{g:?}");
            assert_eq!(batch.pick_targets, plain.pick_targets, "{g:?}");
            if let Lesson::Move(visits) = &stored.lesson {
                for (&slot_seen, &(action, _)) in batch.move_slots.iter().zip(visits) {
                    let seen = Action::from_index(board, slot_seen).expect("a slot");
                    assert_eq!(seen.map(back, board), action, "{g:?}");
                    assert_eq!(slot_seen, slot(board, action, v));
                }
            }
            for &(t, alive) in &stored.survivors {
                let token = usize::from(t.map(v, board).index());
                assert_eq!(batch.survival[token], f32::from(u8::from(alive)), "{g:?}");
                assert_eq!(batch.survival_mask[token], 1.0);
            }
            assert_eq!(
                batch.survival_mask.iter().sum::<f32>(),
                plain.survival_mask.iter().sum::<f32>()
            );
            let reply = stored.reply.map_or(-1, |a| i32::from(slot(board, a, v)));
            assert_eq!(batch.reply, [reply]);
            let h = v0_to(&s, v);
            for (&triple, &plain_triple) in batch.picks.iter().zip(&plain.picks) {
                let mapped =
                    plain_triple.map(|i| board.tile_at(i).expect("a tile").map(h, board).index());
                assert_eq!(triple, mapped, "{g:?}");
            }
        }
    }
}

/// The symmetry that takes the position's own view to the view `v`.
fn v0_to(s: &State, v: Sym) -> Sym {
    view(s, Sym::IDENTITY).inverse().then(v)
}
