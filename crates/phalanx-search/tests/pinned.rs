//! Diogenes' search, pinned before Achilles changes it (design-achilles 1.1): the toys' searches at
//! Diogenes' settings, read from the search at commit 2b95966, bit for bit. Achilles' options must leave
//! every one of them unchanged.

use std::fmt::Write as _;

use phalanx_search::toys::{
    BIASED_RPS, Duel, DuelState, Explicit, FocusOrSplit, FocusState, HeavyPennies,
    HeavyPenniesState, MINIMAX, MOVE_THEN_JOINT, Nim, NimState, PENNIES, Spot,
};
use phalanx_search::{Evaluator, Game, Player, Search, Settings, SplitMix64};

/// The digest of every search below, read from the search at commit 2b95966.
const DIGEST: u64 = 0xc7e4_8f03_4585_2030;

/// A guess of 0 everywhere.
struct Zero;

impl<G: Game> Evaluator<G> for Zero {
    fn value(&mut self, _: &G, _: &G::State) -> f32 {
        0.0
    }
}

/// A guess of ½ everywhere.
struct Half;

impl<G: Game> Evaluator<G> for Half {
    fn value(&mut self, _: &G, _: &G::State) -> f32 {
        0.5
    }
}

/// Living soldiers, the first player's less the second's, over 2.
struct Soldiers;

fn soldiers(health: [[u8; 2]; 2]) -> f32 {
    let living =
        |player: usize| f32::from(health[player].iter().map(|&h| u8::from(h > 0)).sum::<u8>());
    (living(0) - living(1)) / 2.0
}

impl Evaluator<Duel> for Soldiers {
    fn value(&mut self, _: &Duel, s: &DuelState) -> f32 {
        soldiers(s.health)
    }
}

impl Evaluator<FocusOrSplit> for Soldiers {
    fn value(&mut self, _: &FocusOrSplit, s: &FocusState) -> f32 {
        soldiers(s.health)
    }
}

/// The first player takes a sure 7/16 or a joint pick worth ½ (the search's T10).
const SURE_OR_PICK: Explicit = Explicit(&[
    Spot::Move(Player::First, &[1, 2]),
    Spot::Over(0.4375),
    Spot::Joint([2, 2], &[3, 3, 4, 4]),
    Spot::Over(0.5),
    Spot::Over(-1.0),
]);

/// FNV-1a over `text`, continuing from `hash`, as the core's digest of 1,000 games does.
fn fnv1a(hash: u64, text: &str) -> u64 {
    text.bytes().fold(hash, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// A search from `s` at Diogenes' settings, with `simulations` and `table_limit`, from seed 1.
fn searched<G: Game, E: Evaluator<G>>(
    game: &G,
    s: G::State,
    simulations: u32,
    table_limit: u32,
    eval: &mut E,
) -> Search<G> {
    let settings = Settings { simulations, table_limit, ..Settings::default() };
    let mut search = Search::new(settings);
    search.run(game, &s, eval, &mut SplitMix64::new(1)).expect("the toys keep their contract");
    search
}

/// That search in one line: what decides at the root, the simulations spent, the tree's size, the root's
/// value, each of its `options` with its visits and value, and where both pick, both average mixes.
/// Every float is written as its bits.
fn pinned<G: Game, E: Evaluator<G>>(
    name: &str,
    game: &G,
    s: G::State,
    simulations: u32,
    table_limit: u32,
    eval: &mut E,
    options: u32,
) -> String {
    let search = searched(game, s, simulations, table_limit, eval);
    let mut line = format!(
        "{name}: {:?} {} {} {:08x}",
        search.root(),
        search.simulations(),
        search.nodes(),
        search.value().to_bits()
    );
    for option in 0..options {
        let value = search.child_value(option).map(f32::to_bits);
        let _ = write!(line, " {}:{value:?}", search.visits(option));
    }
    let mut mix = Vec::new();
    for player in Player::BOTH {
        search.mix(player, &mut mix);
        for w in &mix {
            let _ = write!(line, " {:016x}", w.to_bits());
        }
    }
    line
}

/// The visits of the root's first `n` options.
fn visits<G: Game>(s: &Search<G>, n: u32) -> Vec<u32> {
    (0..n).map(|option| s.visits(option)).collect()
}

#[test]
fn some_of_the_pins_in_plain_numbers() {
    // MINIMAX: B has 2,920 of the 3,000 visits. Nim from 7: taking 3 has 4,947 of 5,000.
    // MOVE_THEN_JOINT: R has 9,631 of 10,000. Pennies: each combination about a quarter.
    assert_eq!(visits(&searched(&MINIMAX, 0, 3_000, 64, &mut Zero), 3), [22, 2_920, 58]);
    let seven = NimState { stones: 7, to_move: Player::First };
    let nim = searched(&Nim { take: 3 }, seven, 5_000, 64, &mut Zero);
    assert_eq!(visits(&nim, 3), [27, 26, 4_947]);
    let joint = searched(&MOVE_THEN_JOINT, 0, 10_000, 64, &mut Zero);
    assert_eq!(visits(&joint, 3), [117, 252, 9_631]);
    let pennies = searched(&PENNIES, 0, 5_000, 64, &mut Zero);
    assert_eq!(visits(&pennies, 4), [1_317, 1_312, 1_221, 1_150]);
}

#[test]
fn diogenes_searches_the_toys_as_before() {
    let nim = Nim { take: 3 };
    let seven = NimState { stones: 7, to_move: Player::First };
    let eight = NimState { stones: 8, to_move: Player::Second };
    let hurt = HeavyPenniesState { health: [1, 2] };
    let lines = [
        pinned("minimax", &MINIMAX, 0, 3_000, 64, &mut Zero, 3),
        pinned("nim 7", &nim, seven, 5_000, 64, &mut Zero, 3),
        pinned("nim 8, second", &nim, eight, 5_000, 64, &mut Zero, 3),
        pinned("move then joint", &MOVE_THEN_JOINT, 0, 10_000, 64, &mut Zero, 3),
        pinned("sure or pick", &SURE_OR_PICK, 0, 5_000, 64, &mut Zero, 2),
        pinned("pennies", &PENNIES, 0, 5_000, 64, &mut Zero, 4),
        pinned("biased rps", &BIASED_RPS, 0, 20_000, 64, &mut Zero, 9),
        pinned("duel", &Duel, DuelState::START, 5_000, 64, &mut Soldiers, 4),
        pinned("heavy pennies", &HeavyPennies, HeavyPenniesState::START, 20_000, 64, &mut Zero, 4),
        pinned("heavy pennies, hurt", &HeavyPennies, hurt, 20_000, 64, &mut Zero, 4),
        pinned("heavy pennies, 6", &HeavyPennies, HeavyPenniesState::START, 6, 64, &mut Half, 4),
        pinned("focus or split", &FocusOrSplit, FocusState::START, 5_000, 64, &mut Soldiers, 4),
        pinned("sampled pennies", &PENNIES, 0, 20_000, 0, &mut Zero, 4),
        pinned("sampled rps", &BIASED_RPS, 0, 20_000, 0, &mut Zero, 9),
        pinned("sampled heavy", &HeavyPennies, HeavyPenniesState::START, 20_000, 0, &mut Zero, 4),
    ];
    let digest = lines.iter().fold(0xcbf2_9ce4_8422_2325, |hash, line| fnv1a(hash, line));
    assert_eq!(digest, DIGEST, "the digest is {digest:#018x}:\n{}", lines.join("\n"));
}
