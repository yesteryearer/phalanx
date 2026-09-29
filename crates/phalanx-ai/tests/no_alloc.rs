//! Proves the plumbing's hot paths never allocate once their buffers have grown: a counting allocator
//! watches them run.
//!
//! This is the crate's only unsafe code: implementing `GlobalAlloc` is unsafe by definition.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

use phalanx_ai::{Achilles, Heuristic, OneMove, Phalanx, Player, PretendNet, stand_in};
use phalanx_core::{Action, Ruleset, Side, State};
use phalanx_search::{
    Choices, Evaluator, Game, Node, Player as Seat, Search, Settings, SplitMix64, playout,
};

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every call is forwarded unchanged to the system allocator; the wrapper only counts
// allocations made on the current thread, in a thread-local that never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: the caller upholds GlobalAlloc::alloc's contract, which System requires.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `alloc` above, which got it from System with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn allocations_during(work: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.with(Cell::get);
    work();
    ALLOCATIONS.with(Cell::get) - before
}

const POSITIONS: &str = include_str!("../../../tests/reference/positions.tsv");

/// Every reference position: its node and actions, each action played, every combination of both
/// sides' picks where the action leads to a joint pick, the stand-in picks there, Diogenes v0.2's filter
/// on each side's every option, and the heuristic value of each position reached; and in every sixteenth
/// position, a whole uniform playout of each kind and a one-move decision.
#[test]
fn the_plumbing_never_allocates() {
    let rules = Ruleset::default();
    let game = Phalanx::new(rules.clone());
    let filtered = Phalanx::with_free_damage(rules.clone());
    let states: Vec<State> = POSITIONS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            rules.parse(l.split('\t').nth(2).expect("position column")).expect("valid position")
        })
        .collect();
    let heuristic = Heuristic::default();
    let mut rng = SplitMix64::new(3);
    let mut moves: Vec<Action> = Vec::with_capacity(512);
    let mut scratch: Vec<Action> = Vec::with_capacity(512);
    let mut one_move = OneMove::new(rules.clone(), 5, 1.5);
    // The start has more actions than any reference position, so this grows the player's buffer for good.
    let _ = one_move.choose_action(&rules.initial());
    let used = allocations_during(|| {
        for (i, s) in states.iter().enumerate() {
            let _ = black_box(game.node(s));
            game.actions(s, &mut moves);
            for &a in &moves {
                let Some(next) = black_box(game.play(s, a)) else { continue };
                if let Node::Joint([athens, sparta]) = game.node(&next) {
                    for pick_a in 0..athens {
                        for pick_s in 0..sparta {
                            let _ = black_box(game.play_joint(&next, [pick_a, pick_s]));
                        }
                    }
                    for side in Side::BOTH {
                        let _ = black_box(stand_in(&rules, &next, side));
                    }
                    for (seat, count) in [(Seat::First, athens), (Seat::Second, sparta)] {
                        for option in 0..count {
                            let _ = black_box(filtered.filter_pick(&next, seat, option));
                        }
                    }
                }
                let _ = black_box(heuristic.value(&rules, &next));
            }
            if i.is_multiple_of(16) {
                let _ = black_box(playout(&game, s, &mut rng, &mut scratch));
                let _ = black_box(game.playout(s, &mut rng));
                let _ = black_box(one_move.choose_action(s));
            }
        }
    });
    assert_eq!(used, 0);
}

/// A search keeps its buffers (design-diogenes 1.1): once a run has grown them, a second from the same
/// position and seed, which builds the same tree, allocates nothing. At the worked example the root is a
/// move, which lists its actions. After g5-g6:NW both sides choose, so that root lays out its tallies on
/// the first simulation. Both hold for Diogenes v0.2's game, whose filter the search asks at every pick.
#[test]
fn a_second_search_allocates_nothing() {
    let rules = Ruleset::default();
    for game in [Phalanx::new(rules.clone()), Phalanx::with_free_damage(rules.clone())] {
        let q39: State = game
            .rules()
            .parse("A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3")
            .expect("the worked example");
        let step: Action = game.rules().parse("g5-g6:NW").expect("an action");
        let joint = game.play(&q39, step).expect("a move of the worked example");
        assert_eq!(game.node(&joint), Node::Joint([2, 2]), "both sides choose");
        for (name, root) in [("the worked example", q39), ("its joint pick", joint)] {
            let mut search = Search::new(Settings { simulations: 500, ..Settings::default() });
            let mut heuristic = Heuristic::default();
            search
                .run(&game, &root, &mut heuristic, &mut SplitMix64::new(1))
                .expect("a clean search");
            let used = allocations_during(|| {
                let _ =
                    black_box(search.run(&game, &root, &mut heuristic, &mut SplitMix64::new(1)));
            });
            assert_eq!(used, 0, "{name}, {game:?}");
            assert_eq!(search.simulations(), 500, "{name}");
        }
    }
}

/// The pretend network keeps its buffer (design-achilles 2.1): once grown, `evaluate` allocates nothing,
/// for a move with the start's 221 actions, and for a pick where only Athens chooses.
#[test]
fn the_pretend_network_allocates_nothing_once_grown() {
    let game = Phalanx::default();
    let start = game.rules().initial();
    let mut actions = Vec::new();
    game.actions(&start, &mut actions);
    let pick: State = game.rules().parse("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1").expect("a combat");
    let mut net = PretendNet::default();
    let mut priors = Vec::with_capacity(512);
    let _ = net.evaluate(&game, &start, Choices::Actions(Seat::First, &actions), &mut priors);
    let used = allocations_during(|| {
        let moves = Choices::Actions(Seat::First, &actions);
        let _ = black_box(net.evaluate(&game, &start, moves, &mut priors));
        let _ = black_box(net.evaluate(&game, &pick, Choices::Picks(Seat::First, 2), &mut priors));
    });
    assert_eq!(used, 0);
}

/// Achilles' guided search keeps its buffers too (design-achilles A7): once a run has grown them, a second
/// from the same position and seed allocates nothing, at the worked example and at its joint pick.
#[test]
fn a_second_guided_search_allocates_nothing() {
    let game = Phalanx::default();
    let q39: State = game
        .rules()
        .parse("A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3")
        .expect("the worked example");
    let step: Action = game.rules().parse("g5-g6:NW").expect("an action");
    let joint = game.play(&q39, step).expect("a move of the worked example");
    for (name, root) in [("the worked example", q39), ("its joint pick", joint)] {
        let mut search = Search::new(Settings { simulations: 200, ..Achilles::settings() });
        let mut net = PretendNet::default();
        search.run(&game, &root, &mut net, &mut SplitMix64::new(1)).expect("a clean search");
        let used = allocations_during(|| {
            let _ = black_box(search.run(&game, &root, &mut net, &mut SplitMix64::new(1)));
        });
        assert_eq!(used, 0, "{name}");
        assert_eq!(search.simulations(), 200, "{name}");
    }
}
