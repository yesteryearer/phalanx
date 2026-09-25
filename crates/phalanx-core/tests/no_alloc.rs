//! Proves the engine's hot paths never allocate: a counting allocator watches them run.
//!
//! This is the only unsafe code in the workspace: implementing `GlobalAlloc` is unsafe by definition.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

use phalanx_core::{Ruleset, State};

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

#[test]
fn legal_actions_never_allocate() {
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
                let _ = black_box(action);
            }
        }
    });
    assert_eq!(used, 0);
}
