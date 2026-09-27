//! Batched evaluation (design-achilles-v0.1 3.1, 3.2): callers on many threads each get their own answer;
//! a batch forms once enough requests wait, once every caller waits, or once the time allowed has passed;
//! stopping wakes everyone; and the network's logits become exactly the search's values and priors.
#![allow(clippy::float_cmp, reason = "the values and priors are exact binary fractions")]

use std::thread;
use std::time::{Duration, Instant};

use phalanx_ai::Phalanx;
use phalanx_core::{Action, Ruleset, State};
use phalanx_learn::encode::{GLOBALS, TILE_FEATURES, Triple, global, latest_win};
use phalanx_learn::net::{AnswerError, Batcher, NetEvaluator, Request, Taken, judge, softmax};
use phalanx_search::{Choices, Evaluator, FirstPlay, Game, Player, Search, Settings, SplitMix64};

mod common;
use common::{EVEN, Fake, StopOnFailure, VARIED, outputs, serve};

/// A request whose first whole-board number is `tag`, with `slots` and `picks`.
fn request(tag: f32, slots: Vec<u16>, picks: Vec<Triple>) -> Request {
    let mut globals = [0.0; GLOBALS];
    globals[0] = tag;
    Request { tiles: vec![tag; 2 * TILE_FEATURES], globals, slots, picks }
}

/// Waits until `pending` requests are waiting in `batcher`.
fn wait_for(batcher: &Batcher, pending: usize) {
    let start = Instant::now();
    while batcher.counts().1 < pending {
        assert!(start.elapsed() < Duration::from_secs(20), "{:?}", batcher.counts());
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn each_caller_gets_its_own_answer() {
    // Eight callers each tag their request; the network echoes the tag in its logits.
    let echo = Fake {
        value: |_, globals| [globals[0], 0.0, -globals[0]],
        moves: |slot| f32::from(slot),
        picks: |t| [f32::from(t[0]), f32::from(t[1])],
    };
    let batcher = Batcher::new();
    let callers: Vec<_> = (0..8).map(|_| batcher.join()).collect();
    thread::scope(|scope| {
        for (i, caller) in (0u16..).zip(callers) {
            scope.spawn(move || {
                let tag = f32::from(i);
                let answer = caller
                    .ask(request(tag, vec![i, 100 + i], vec![[u8::try_from(i).unwrap(), 9, 7]]))
                    .expect("an answer");
                assert_eq!(answer.value, [tag, 0.0, -tag]);
                assert_eq!(answer.moves, [tag, f32::from(100 + i)]);
                assert_eq!(answer.picks, [[tag, 9.0]]);
            });
        }
        let driver = batcher.clone();
        scope.spawn(move || {
            // Every caller has left once its answer came: close so the server stops.
            while driver.counts().0 > 0 {
                thread::sleep(Duration::from_millis(1));
            }
            driver.close();
        });
        let sizes = serve(&batcher, 8, &echo);
        assert_eq!(sizes.iter().sum::<usize>(), 8);
    });
}

#[test]
fn a_batch_lays_its_requests_out_in_order() {
    let batcher = Batcher::new();
    let callers: Vec<_> = (0..3).map(|_| batcher.join()).collect();
    thread::scope(|scope| {
        let _failing = StopOnFailure(batcher.clone());
        let [a, b, c]: [_; 3] = callers.try_into().ok().expect("three callers");
        scope.spawn(move || a.ask(request(1.0, vec![5, 6], Vec::new())));
        wait_for(&batcher, 1);
        scope.spawn(move || b.ask(request(2.0, Vec::new(), vec![[1, 2, 3], [4, 5, 6]])));
        wait_for(&batcher, 2);
        scope.spawn(move || c.ask(request(3.0, vec![7], vec![[7, 8, 9]])));
        wait_for(&batcher, 3);
        let Taken::Batch(batch) = batcher.take(10, Duration::from_secs(10)) else {
            panic!("a batch of the three")
        };
        assert_eq!(batch.len(), 3);
        let tiles: Vec<f32> =
            [1.0, 2.0, 3.0].iter().flat_map(|&t| vec![t; 2 * TILE_FEATURES]).collect();
        assert_eq!(batch.tiles, tiles);
        assert_eq!(batch.globals.len(), 3 * GLOBALS);
        assert_eq!(
            [batch.globals[0], batch.globals[GLOBALS], batch.globals[2 * GLOBALS]],
            [1.0, 2.0, 3.0]
        );
        assert_eq!(batch.slots, [5, 6, 7]);
        assert_eq!(batch.slot_rows, [0, 0, 2]);
        assert_eq!(batch.picks, [[1, 2, 3], [4, 5, 6], [7, 8, 9]]);
        assert_eq!(batch.pick_rows, [1, 1, 2]);
        let (values, moves, picks) = outputs(&batch, &EVEN);
        (*batch).answer(&values, &moves, &picks).expect("answers that fit");
    });
}

#[test]
fn a_batch_forms_once_the_most_are_waiting() {
    // Five callers wait; batches of at most three take three, then the last two, since then every
    // caller is waiting.
    let batcher = Batcher::new();
    let callers: Vec<_> = (0..5).map(|_| batcher.join()).collect();
    thread::scope(|scope| {
        let _failing = StopOnFailure(batcher.clone());
        for caller in callers {
            scope.spawn(move || {
                caller.ask(request(0.0, Vec::new(), Vec::new())).expect("an answer")
            });
        }
        wait_for(&batcher, 5);
        let long = Duration::from_secs(20);
        let Taken::Batch(first) = batcher.take(3, long) else { panic!("a batch") };
        assert_eq!(first.len(), 3);
        assert_eq!(batcher.counts(), (5, 2, 3));
        let start = Instant::now();
        let Taken::Batch(second) = batcher.take(3, long) else { panic!("a batch") };
        assert_eq!(second.len(), 2);
        assert!(start.elapsed() < Duration::from_secs(10), "every caller was waiting: no wait");
        for batch in [first, second] {
            let (values, moves, picks) = outputs(&batch, &EVEN);
            (*batch).answer(&values, &moves, &picks).expect("answers that fit");
        }
    });
    assert_eq!(batcher.counts(), (0, 0, 0));
}

#[test]
fn a_batch_forms_once_every_caller_waits() {
    let batcher = Batcher::new();
    let callers: Vec<_> = (0..3).map(|_| batcher.join()).collect();
    thread::scope(|scope| {
        let _failing = StopOnFailure(batcher.clone());
        for caller in callers {
            scope.spawn(move || {
                caller.ask(request(0.0, Vec::new(), Vec::new())).expect("an answer")
            });
        }
        wait_for(&batcher, 3);
        let start = Instant::now();
        let Taken::Batch(batch) = batcher.take(100, Duration::from_secs(20)) else {
            panic!("a batch")
        };
        assert_eq!(batch.len(), 3);
        assert!(start.elapsed() < Duration::from_secs(10));
        let (values, moves, picks) = outputs(&batch, &EVEN);
        (*batch).answer(&values, &moves, &picks).expect("answers that fit");
    });
}

#[test]
fn a_batch_forms_once_the_time_allowed_has_passed() {
    // Two callers, one of which never asks: the other's request waits out the time allowed.
    let batcher = Batcher::new();
    let (asking, idle) = (batcher.join(), batcher.join());
    thread::scope(|scope| {
        let _failing = StopOnFailure(batcher.clone());
        scope.spawn(move || asking.ask(request(0.0, Vec::new(), Vec::new())).expect("an answer"));
        wait_for(&batcher, 1);
        let start = Instant::now();
        let Taken::Batch(batch) = batcher.take(100, Duration::from_millis(50)) else {
            panic!("a batch")
        };
        assert!(start.elapsed() >= Duration::from_millis(50));
        assert_eq!(batch.len(), 1);
        let (values, moves, picks) = outputs(&batch, &EVEN);
        (*batch).answer(&values, &moves, &picks).expect("answers that fit");
    });
    // With nothing waiting, the time allowed passes idle.
    let start = Instant::now();
    assert!(matches!(batcher.take(100, Duration::from_millis(20)), Taken::Idle));
    assert!(start.elapsed() >= Duration::from_millis(20));
    drop(idle);
}

#[test]
fn closing_ends_the_batches_once_the_waiting_are_taken() {
    let batcher = Batcher::new();
    let caller = batcher.join();
    thread::scope(|scope| {
        let _failing = StopOnFailure(batcher.clone());
        let handle = scope.spawn(move || caller.ask(request(0.0, Vec::new(), Vec::new())));
        wait_for(&batcher, 1);
        batcher.close();
        let Taken::Batch(batch) = batcher.take(100, Duration::from_secs(20)) else {
            panic!("the waiting request first")
        };
        let (values, moves, picks) = outputs(&batch, &EVEN);
        (*batch).answer(&values, &moves, &picks).expect("answers that fit");
        assert!(handle.join().expect("the caller's thread").is_some());
    });
    assert!(matches!(batcher.take(100, Duration::from_secs(20)), Taken::Done));
    let late = batcher.join();
    assert_eq!(late.ask(request(0.0, Vec::new(), Vec::new())), None, "no request after closing");
}

#[test]
fn stopping_wakes_every_caller_without_an_answer() {
    let batcher = Batcher::new();
    let callers: Vec<_> = (0..4).map(|_| batcher.join()).collect();
    thread::scope(|scope| {
        let _failing = StopOnFailure(batcher.clone());
        let handles: Vec<_> = callers
            .into_iter()
            .map(|caller| {
                scope.spawn(move || {
                    let first = caller.ask(request(0.0, Vec::new(), Vec::new()));
                    let second = caller.ask(request(0.0, Vec::new(), Vec::new()));
                    (first, second)
                })
            })
            .collect();
        wait_for(&batcher, 4);
        batcher.stop();
        for handle in handles {
            assert_eq!(handle.join().expect("a caller's thread"), (None, None));
        }
    });
    assert!(batcher.stopped());
    assert!(matches!(batcher.take(1, Duration::from_secs(20)), Taken::Done));
}

#[test]
fn a_batch_dropped_unanswered_wakes_its_callers() {
    let batcher = Batcher::new();
    let (first, second) = (batcher.join(), batcher.join());
    thread::scope(|scope| {
        let _failing = StopOnFailure(batcher.clone());
        let dropped = scope.spawn(move || first.ask(request(0.0, Vec::new(), Vec::new())));
        wait_for(&batcher, 1);
        let Taken::Batch(batch) = batcher.take(1, Duration::from_secs(20)) else {
            panic!("a batch")
        };
        assert_eq!(batcher.counts(), (2, 0, 1));
        drop(batch);
        assert_eq!(dropped.join().expect("the caller's thread"), None);
        // The other caller is served as before.
        let served = scope.spawn(move || second.ask(request(0.0, Vec::new(), Vec::new())));
        wait_for(&batcher, 1);
        let Taken::Batch(batch) = batcher.take(1, Duration::from_secs(20)) else {
            panic!("a batch")
        };
        let (values, moves, picks) = outputs(&batch, &EVEN);
        (*batch).answer(&values, &moves, &picks).expect("answers that fit");
        assert!(served.join().expect("the caller's thread").is_some());
    });
    assert_eq!(batcher.counts(), (0, 0, 0));
}

#[test]
fn answers_that_do_not_fit_are_refused() {
    let batcher = Batcher::new();
    let caller = batcher.join();
    thread::scope(|scope| {
        let _failing = StopOnFailure(batcher.clone());
        let handle = scope.spawn(move || {
            let answers: Vec<_> =
                (0..3).map(|_| caller.ask(request(0.0, vec![1, 2], vec![[0, 1, 2]]))).collect();
            answers
        });
        for (values, moves, picks, error) in [
            (vec![0.0; 2], vec![0.0; 2], vec![0.0; 2], AnswerError::Values),
            (vec![0.0; 3], vec![0.0; 3], vec![0.0; 2], AnswerError::Moves),
            (vec![0.0; 3], vec![0.0; 2], vec![0.0; 1], AnswerError::Picks),
        ] {
            wait_for(&batcher, 1);
            let Taken::Batch(batch) = batcher.take(1, Duration::from_secs(20)) else {
                panic!("a batch")
            };
            assert_eq!((*batch).answer(&values, &moves, &picks), Err(error));
        }
        assert_eq!(handle.join().expect("the caller's thread"), [None, None, None]);
    });
}

fn rules() -> Ruleset {
    Ruleset::default()
}

fn at(ppn: &str) -> State {
    rules().parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"))
}

/// Runs `body` with a network evaluator whose batcher `fake` serves, and returns what it returns.
fn with_net<T: Send>(
    fake: &Fake,
    extras: bool,
    body: impl FnOnce(&mut NetEvaluator) -> T + Send,
) -> T {
    let batcher = Batcher::new();
    let mut eval = NetEvaluator::new(batcher.join(), extras);
    thread::scope(|scope| {
        let result = scope.spawn(move || {
            let result = body(&mut eval);
            drop(eval);
            result
        });
        let driver = batcher.clone();
        let closer = scope.spawn(move || {
            while driver.counts().0 > 0 {
                thread::sleep(Duration::from_millis(1));
            }
            driver.close();
        });
        let _ = serve(&batcher, 64, fake);
        closer.join().expect("the closer");
        result.join().expect("the body")
    })
}

const FACE_OFF: &str = "A M 5 1-0 AHe5N4 SHe6S3*";
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

#[test]
fn the_value_is_the_chance_of_winning_less_losing_for_athens() {
    let game = Phalanx::default();
    let sure = Fake { value: |_, _| [0.0, f32::NEG_INFINITY, f32::NEG_INFINITY], ..EVEN };
    let lost = Fake { value: |_, _| [f32::NEG_INFINITY, f32::NEG_INFINITY, 0.0], ..EVEN };
    let athens = at(FACE_OFF);
    let sparta = at("S M 6 1-0 AHe5N4 SHe6S3*");
    // A sure win for the side to act is worth the latest win's 0.988, to Athens or against her.
    assert_eq!(with_net(&sure, true, |net| net.value(&game, &athens)), 0.988);
    assert_eq!(with_net(&sure, true, |net| net.value(&game, &sparta)), -0.988);
    assert_eq!(with_net(&lost, true, |net| net.value(&game, &athens)), -0.988);
    assert_eq!(with_net(&lost, true, |net| net.value(&game, &sparta)), 0.988);
    assert_eq!(with_net(&EVEN, true, |net| net.value(&game, &athens)), 0.0, "⅓ − ⅓");
    // The network sees the side flag: Athens' 1 and Sparta's 0.
    let flag = Fake { value: |_, globals| [globals[global::ATHENS], 0.0, 0.0], ..EVEN };
    let mut chances = Vec::new();
    softmax(&[1.0, 0.0, 0.0], &mut chances);
    #[expect(clippy::cast_possible_truncation, reason = "the f32 the value narrows to")]
    let tilted = (latest_win(&rules()) * (chances[0] - chances[2])) as f32;
    assert_eq!(with_net(&flag, true, |net| net.value(&game, &athens)), tilted);
    assert_eq!(with_net(&flag, true, |net| net.value(&game, &sparta)), 0.0);
    assert_eq!(judge(&rules(), &athens, [0.0, f32::NEG_INFINITY, f32::NEG_INFINITY]), 0.988);
}

#[test]
fn move_priors_are_the_softmax_over_the_legal_slots() {
    let game = Phalanx::default();
    let q39 = at(Q39);
    let mut actions = Vec::new();
    game.actions(&q39, &mut actions);
    assert_eq!(actions.len(), 98);
    // Even logits give each of the 98 moves 1/98.
    let (priors, value) = with_net(&EVEN, true, |net| {
        let mut priors = Vec::new();
        let value =
            net.evaluate(&game, &q39, Choices::Actions(Player::First, &actions), &mut priors);
        (priors, value)
    });
    assert_eq!(priors, vec![1.0 / 98.0; 98]);
    assert_eq!(value, 0.0);
    // One slot's logit 0 and the rest −∞: all the weight on its move, g5-f5:NW, at its place in the list.
    let kill: Action = rules().parse("g5-f5:NW").expect("an action");
    let place = actions.iter().position(|&a| a == kill).expect("a legal action");
    let only = Fake { moves: |slot| if slot == 3_677 { 0.0 } else { f32::NEG_INFINITY }, ..EVEN };
    assert_eq!(
        kill.index(),
        3_677,
        "g5 is tile 32, and a step west is slot 4: 32 × 114 + 4 × 6 + 5"
    );
    let priors = with_net(&only, true, |net| {
        let mut priors = Vec::new();
        let _ = net.evaluate(&game, &q39, Choices::Actions(Player::First, &actions), &mut priors);
        priors
    });
    for (i, p) in priors.iter().enumerate() {
        assert_eq!(*p, if i == place { 1.0 } else { 0.0 }, "move {i}");
    }
}

#[test]
fn sparta_moves_are_asked_about_in_her_view() {
    // Sparta's e6:S is e4:N in her view, turned half a turn: tile 22, a turn, facing N: slot 2,508.
    let game = Phalanx::default();
    let s = at("S M 8 0-0 AHe5S2 SHe6N4");
    let mut actions = Vec::new();
    game.actions(&s, &mut actions);
    let turn: Action = rules().parse("e6:S").expect("an action");
    let place = actions.iter().position(|&a| a == turn).expect("a legal action");
    let only = Fake { moves: |slot| if slot == 2_508 { 0.0 } else { f32::NEG_INFINITY }, ..EVEN };
    let priors = with_net(&only, true, |net| {
        let mut priors = Vec::new();
        let _ = net.evaluate(&game, &s, Choices::Actions(Player::Second, &actions), &mut priors);
        priors
    });
    assert_eq!(priors[place], 1.0);
    assert_eq!(priors.iter().sum::<f64>(), 1.0);
    assert_eq!(turn.perspective_index(rules().board(), phalanx_core::Side::Sparta), 2_508);
}

#[test]
fn pick_priors_multiply_each_strikers_chances() {
    // Only Sparta picks: d7 between d6 and c6 (bit 0), e7 between e6 and d6 (bit 1). In her view d7 is f3
    // (16) and e7 is e3 (15). d7 always strikes its first target, and e7 either: options 0 and 2 get ½.
    let game = Phalanx::default();
    let s = at("S C 8 0-0 AHc6NW4 AHd6NW4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4");
    assert_eq!(game.node(&s), phalanx_search::Node::Joint([1, 4]));
    let split =
        Fake { picks: |t| if t[0] == 16 { [0.0, f32::NEG_INFINITY] } else { [0.0, 0.0] }, ..EVEN };
    let priors = with_net(&split, true, |net| {
        let mut priors = Vec::new();
        let _ = net.evaluate(&game, &s, Choices::Picks(Player::Second, 4), &mut priors);
        priors
    });
    assert_eq!(priors, [0.5, 0.0, 0.5, 0.0]);
    // The triples the network was asked about, recorded through its logits: the first target's token.
    let first = Fake { picks: |t| [f32::from(t[0]), f32::from(t[1]) + f32::from(t[2])], ..EVEN };
    let priors = with_net(&first, true, |net| {
        let mut priors = Vec::new();
        let _ = net.evaluate(&game, &s, Choices::Picks(Player::Second, 4), &mut priors);
        priors
    });
    // d7's logits (16, 47) and e7's (15, 45): each picks its second target with chance σ(31) and σ(30).
    let (d7, e7) = (1.0 / (1.0 + (-31.0_f64).exp()), 1.0 / (1.0 + (-30.0_f64).exp()));
    let want = [(1.0 - d7) * (1.0 - e7), d7 * (1.0 - e7), (1.0 - d7) * e7, d7 * e7];
    for (got, want) in priors.iter().zip(want) {
        assert!((got - want).abs() < 1e-12, "{got} against {want}");
    }
}

#[test]
fn a_failed_evaluator_stops_the_search() {
    let game = Phalanx::default();
    let batcher = Batcher::new();
    let mut net = NetEvaluator::new(batcher.join(), true);
    batcher.stop();
    let q39 = at(Q39);
    assert_eq!(net.value(&game, &q39), 0.0);
    assert!(net.failed());
    let mut actions = Vec::new();
    game.actions(&q39, &mut actions);
    let mut priors = Vec::new();
    let _ = net.evaluate(&game, &q39, Choices::Actions(Player::First, &actions), &mut priors);
    assert_eq!(priors.len(), 98);
    assert!(priors.iter().all(|p| p.is_nan()));
    let mut search = Search::new(Settings {
        simulations: 10,
        first_play: FirstPlay::Fixed(0.0),
        ..Settings::default()
    });
    assert_eq!(
        search.run(&game, &q39, &mut net, &mut SplitMix64::new(1)),
        Err(phalanx_search::SearchError::Priors)
    );
}

/// The result of an Achilles-style search from `s`: the root's visits, value and tree size.
fn searched(net: &mut NetEvaluator, s: &State, seed: u64) -> (Vec<u32>, u32, usize) {
    let game = Phalanx::default();
    let settings =
        Settings { simulations: 60, first_play: FirstPlay::Fixed(0.0), ..Settings::default() };
    let mut search = Search::new(settings);
    search.run(&game, s, net, &mut SplitMix64::new(seed)).expect("the network's priors fit");
    let options = match game.node(s) {
        phalanx_search::Node::Move(_) => {
            let mut actions = Vec::new();
            game.actions(s, &mut actions);
            u32::try_from(actions.len()).unwrap()
        }
        phalanx_search::Node::Joint([a, b]) => a * b,
        phalanx_search::Node::Over(_) => 0,
    };
    ((0..options).map(|o| search.visits(o)).collect(), search.value().to_bits(), search.nodes())
}

#[test]
fn searches_in_parallel_get_the_answers_they_would_alone() {
    let positions = [
        at(Q39),
        at(FACE_OFF),
        at("S C 8 0-0 AHc6NW4 AHd6NW4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4"),
        at("A C 9 0-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4"),
    ];
    // Each alone, one request at a time.
    let alone: Vec<_> = positions
        .iter()
        .enumerate()
        .map(|(i, s)| with_net(&VARIED, true, |net| searched(net, s, u64::try_from(i).unwrap())))
        .collect();
    // All four at once, in batches of up to four.
    let batcher = Batcher::new();
    let nets: Vec<NetEvaluator> =
        positions.iter().map(|_| NetEvaluator::new(batcher.join(), true)).collect();
    let (together, sizes) = thread::scope(|scope| {
        let handles: Vec<_> = nets
            .into_iter()
            .zip(&positions)
            .enumerate()
            .map(|(i, (mut net, s))| {
                scope.spawn(move || searched(&mut net, s, u64::try_from(i).unwrap()))
            })
            .collect();
        let driver = batcher.clone();
        let closer = scope.spawn(move || {
            while driver.counts().0 > 0 {
                thread::sleep(Duration::from_millis(1));
            }
            driver.close();
        });
        let sizes = serve(&batcher, 4, &VARIED);
        closer.join().expect("the closer");
        let together: Vec<_> = handles.into_iter().map(|h| h.join().expect("a search")).collect();
        (together, sizes)
    });
    assert_eq!(together, alone);
    assert!(
        sizes.iter().any(|&n| n > 1),
        "some batches held several searches' requests: {sizes:?}"
    );
}
