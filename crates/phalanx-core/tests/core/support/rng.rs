//! Seeded random play for tests and benchmarks: `SplitMix64` and a driver that plays uniformly random
//! plies. It never allocates, so the allocation guard can run it too.
#![allow(dead_code, reason = "each test binary uses a different part")]

use phalanx_core::{Action, Assignment, CombatReport, Options, Pick, Ruleset, Side, State};

/// `SplitMix64` (Steele, Lea and Flood, 2014), with the constants of Vigna's reference implementation.
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> SplitMix64 {
        SplitMix64(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `n`, which must be positive. The modulo bias is negligible for the small counts
    /// used here.
    pub fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n).expect("a count fits in u64");
        usize::try_from(self.next_u64() % n).expect("below a usize")
    }
}

/// One ply of random play: the position before, the action, the combat it led to, each side's
/// picks, and the result.
#[derive(Clone, Copy, Debug)]
pub struct Ply {
    pub before: State,
    pub action: Action,
    pub combat: State,
    pub picks: [Assignment; 2],
    pub after: State,
    pub report: CombatReport,
}

/// One uniformly random ply from `before`, which must await an action: a random legal action, then a
/// random target for each striker with two options.
pub fn random_ply(rules: &Ruleset, before: &State, rng: &mut SplitMix64) -> Ply {
    let count = rules.legal_actions(before).count();
    let action = rules.legal_actions(before).nth(rng.below(count)).expect("a side to move can act");
    let combat = rules.apply_action(before, action).expect("a legal action applies");
    let mut picks = [Assignment::new(), Assignment::new()];
    for st in rules.strikers(&combat).as_slice() {
        if let Options::Two { left, right } = st.options {
            let target = if rng.below(2) == 0 { left } else { right };
            let side = usize::from(st.side == Side::Sparta);
            assert!(picks[side].insert(Pick { striker: st.tile, target }));
        }
    }
    let (after, report) = rules.resolve_combat(&combat, &picks[0], &picks[1]).expect("valid picks");
    Ply { before: *before, action, combat, picks, after, report }
}

/// Plays `plies` uniformly random plies from the start, beginning a new game whenever one ends, and
/// hands each ply to `visit`.
pub fn random_plies(rules: &Ruleset, seed: u64, plies: usize, mut visit: impl FnMut(&Ply)) {
    let mut rng = SplitMix64::new(seed);
    let mut state = rules.initial();
    for _ in 0..plies {
        let ply = random_ply(rules, &state, &mut rng);
        visit(&ply);
        state = if ply.after.outcome().is_some() { rules.initial() } else { ply.after };
    }
}

/// Plays one uniformly random game from the start, handing each ply to `visit`, for at most twice the
/// round limit in plies. Returns the last position, which has an outcome unless the game outlasted
/// its limit.
pub fn random_game(rules: &Ruleset, rng: &mut SplitMix64, mut visit: impl FnMut(&Ply)) -> State {
    let mut state = rules.initial();
    for _ in 0..2 * usize::from(rules.params().round_limit) {
        if state.outcome().is_some() {
            break;
        }
        let ply = random_ply(rules, &state, rng);
        visit(&ply);
        state = ply.after;
    }
    state
}
