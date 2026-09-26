//! Proves the engine's hot paths never allocate: a counting allocator watches them run.
//!
//! This is the only unsafe code in the workspace: implementing `GlobalAlloc` is unsafe by definition.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

use phalanx_core::{Assignment, Options, Pick, Ruleset, Side, State};

#[path = "core/support/rng.rs"]
mod rng;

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

/// Every legal action of every reference position, previewed and played: generation, apply, the combat
/// queries, and resolve with every chooser striking left; then 10,000 random plies through whole games.
#[test]
fn a_ply_never_allocates() {
    let rules = Ruleset::default();
    let states: Vec<State> = POSITIONS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            rules.parse(l.split('\t').nth(2).expect("position column")).expect("valid position")
        })
        .collect();
    let used = allocations_during(|| {
        for state in &states {
            for action in rules.legal_actions(state) {
                let _ = black_box(rules.preview(state, action).expect("a legal action previews"));
                let combat = rules.apply_action(state, action).expect("a legal action applies");
                let mut picks = [Assignment::new(), Assignment::new()];
                for st in rules.strikers(&combat).as_slice() {
                    let targets = match st.options {
                        Options::One(t) => [t, t],
                        Options::Two { left, right } => {
                            let side = usize::from(st.side == Side::Sparta);
                            assert!(picks[side].insert(Pick { striker: st.tile, target: left }));
                            [left, right]
                        }
                    };
                    for t in targets {
                        let _ = black_box(rules.strike(&combat, st.tile, t));
                    }
                }
                let _ = black_box(rules.walls(&combat).count());
                let _ = black_box(rules.supports(&combat).count());
                let _ = black_box(rules.pending(&combat));
                for p in combat.pieces(Side::Athens).iter().chain(combat.pieces(Side::Sparta)) {
                    let _ = black_box(rules.bonus(&combat, p.tile));
                }
                let _ = black_box(
                    rules.resolve_combat(&combat, &picks[0], &picks[1]).expect("valid picks"),
                );
            }
        }
        rng::random_plies(&rules, 7, 10_000, |ply| {
            let _ = black_box(rules.preview(&ply.before, ply.action));
        });
    });
    assert_eq!(used, 0);
}
