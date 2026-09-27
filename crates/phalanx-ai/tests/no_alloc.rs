//! Proves the plumbing's hot paths never allocate once their buffers have grown: a counting allocator
//! watches them run.
//!
//! This is the crate's only unsafe code: implementing `GlobalAlloc` is unsafe by definition.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

use phalanx_ai::{Heuristic, OneMove, Phalanx, Player, stand_in};
use phalanx_core::{Action, Ruleset, Side, State};
use phalanx_search::{Game, Node, SplitMix64, playout};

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
/// sides' picks where the action leads to a joint pick, the stand-in picks there, and the heuristic value
/// of each position reached; and in every sixteenth position, a whole uniform playout of each kind and a
/// one-move decision.
#[test]
fn the_plumbing_never_allocates() {
    let rules = Ruleset::default();
    let game = Phalanx::new(rules.clone());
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
