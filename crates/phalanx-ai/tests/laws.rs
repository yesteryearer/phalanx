//! Laws the players, the adapter and the leaf value obey on random positions (design-search A2, A4, B3,
//! B4): picks always fit, both sides are treated alike, and the adapter's joint picks cover every
//! combination of both sides' picks.
#![allow(clippy::float_cmp, reason = "negation is exact, so the values must be equal exactly")]

use std::fmt::Write as _;

use phalanx_ai::{Heuristic, OneMove, Phalanx, Player, stand_in};
use phalanx_core::{
    Assignment, Facing, Options, Phase, Pick, Piece, Ruleset, Side, State, Sym, Symmetric,
};
use phalanx_search::{Game, Node};
use proptest::prelude::*;

/// A position under the default rules, written as PPN: `tiles` in canonical order are split between the
/// sides at `split`, and each piece takes its facing, health and whether it has stepped from `looks`.
fn position(
    tiles: &[u8],
    split: usize,
    looks: &[(u8, u8, bool)],
    turn: u16,
    combat: bool,
) -> State {
    let rules = Ruleset::default();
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
    /// A position awaiting an action, or with its combat pending: 1 to 11 pieces a side on distinct
    /// tiles, the sides mixed, on turns up to 118 so that its flip, a turn later, ends like it.
    fn arb_position(combat: bool)(
        tiles in proptest::collection::btree_set(0u8..61, 2..=22)
            .prop_map(|tiles| tiles.into_iter().collect::<Vec<u8>>())
            .prop_shuffle(),
        split_seed in any::<usize>(),
        looks in proptest::collection::vec((0u8..6, 1u8..=4, any::<bool>()), 22),
        turn in 1u16..=118,
    ) -> State {
        let n = tiles.len();
        let (low, high) = (n.saturating_sub(11).max(1), 11.min(n - 1));
        position(&tiles, low + split_seed % (high - low + 1), &looks, turn, combat)
    }
}

/// The position turned half a turn, with the sides swapped and the turn moved on by one, so that the
/// other side acts: the same position from the other side's seat.
fn flip(rules: &Ruleset, s: &State) -> State {
    let board = rules.board();
    let turned = s.map(Sym::ROT180, board);
    let piece = |side: Side, p: &Piece| {
        let star = if p.stepped { "" } else { "*" };
        format!(" {}H{}{}{}{star}", side.letter(), board.name(p.tile), p.facing.code(), p.health)
    };
    let phase = if s.phase() == Phase::Combat { 'C' } else { 'M' };
    let turn = s.turn() + 1;
    let mut text = format!(
        "{} {phase} {turn} {}-{}",
        Side::to_act_on(turn).letter(),
        s.points(Side::Sparta),
        s.points(Side::Athens)
    );
    for side in Side::BOTH {
        for p in turned.pieces(side.other()) {
            text += &piece(side, p);
        }
    }
    rules.parse(&text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// Every assignment of `side` for the combat pending in `s`, by trying each of its two-option strikers'
/// two targets, in no particular order.
fn every_assignment(rules: &Ruleset, s: &State, side: Side) -> Vec<Assignment> {
    let mut all = vec![Assignment::new()];
    for st in rules.strikers(s).choosers(side) {
        if let Options::Two { left, right } = st.options {
            all = all
                .into_iter()
                .flat_map(|picks| {
                    [left, right].map(|target| {
                        let mut more = picks;
                        assert!(more.insert(Pick { striker: st.tile, target }));
                        more
                    })
                })
                .collect();
        }
    }
    all
}

/// Checks the joint pick at `s`: each combination of both sides' options reaches the position its
/// assignments resolve to, between them the options reach exactly what every pair of assignments does,
/// and an option past either side's count is refused.
fn every_combination_resolves(rules: &Ruleset, s: &State) -> Result<(), String> {
    let game = Phalanx::new(rules.clone());
    let Node::Joint([athens, sparta]) = game.node(s) else {
        return Err("not a joint pick".into());
    };
    let [every_a, every_s] = Side::BOTH.map(|side| every_assignment(rules, s, side));
    let counts = [athens, sparta].map(|n| usize::try_from(n).unwrap_or(usize::MAX));
    if [every_a.len(), every_s.len()] != counts {
        return Err(format!(
            "{counts:?} options for {} and {} assignments",
            every_a.len(),
            every_s.len()
        ));
    }
    let mut reached = Vec::new();
    for a in 0..athens {
        for b in 0..sparta {
            let next =
                game.play_joint(s, [a, b]).ok_or(format!("options {a}, {b} were refused"))?;
            if !matches!(next.phase(), Phase::Move | Phase::Over(_)) {
                return Err(format!("options {a}, {b} left the combat pending"));
            }
            reached.push(rules.show(&next).to_string());
        }
    }
    let mut expected = Vec::new();
    for picks_a in &every_a {
        for picks_s in &every_s {
            let (next, _) =
                rules.resolve_combat(s, picks_a, picks_s).map_err(|e| format!("{e:?}"))?;
            expected.push(rules.show(&next).to_string());
        }
    }
    reached.sort_unstable();
    expected.sort_unstable();
    if reached != expected {
        return Err("the options reach other positions than the assignments do".into());
    }
    if game.play_joint(s, [athens, 0]).is_some() || game.play_joint(s, [0, sparta]).is_some() {
        return Err("an option past a side's count was accepted".into());
    }
    Ok(())
}

/// The reference games (spec 11.2) hold 18 combats in which both sides choose, where random positions
/// almost never do (3 in 1,000): at each, every combination of both sides' picks is tried. The games
/// began from v1's start, six a side, and their positions follow the simulator's v1 rules, so only their
/// geometry matters here, which is what decides who chooses.
#[test]
fn every_combination_where_both_sides_choose_in_the_reference_games() {
    const V1_START: &str = "A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4";
    let rules = Ruleset::default();
    let game = Phalanx::new(rules.clone());
    let mut before = V1_START.to_string();
    let (mut current, mut both) = ("", 0);
    for line in
        include_str!("../../../tests/reference/games.tsv").lines().filter(|l| !l.starts_with('#'))
    {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols[0] != current {
            current = cols[0];
            before = V1_START.to_string();
        }
        if !cols[4].is_empty() && !cols[5].is_empty() {
            let s: State = rules.parse(&before).expect("a recorded position");
            let joint =
                game.play(&s, rules.parse(cols[3]).expect("a recorded action")).expect("legal");
            let Node::Joint([athens, sparta]) = game.node(&joint) else {
                panic!("{line}: no joint pick")
            };
            assert!(athens > 1 && sparta > 1, "{line}: both sides choose");
            every_combination_resolves(&rules, &joint).unwrap_or_else(|e| panic!("{line}: {e}"));
            both += 1;
        }
        before = cols[7].to_string();
    }
    assert_eq!(both, 18);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn stand_in_picks_fit_and_treat_both_sides_alike(s in arb_position(true)) {
        let rules = Ruleset::default();
        let flipped = flip(&rules, &s);
        for side in Side::BOTH {
            let picks = stand_in(&rules, &s, side);
            prop_assert_eq!(rules.validate_assignment(&s, side, &picks), Ok(()));
            prop_assert_eq!(stand_in(&rules, &flipped, side.other()), picks.map(Sym::ROT180, rules.board()));
        }
    }

    #[test]
    fn the_heuristic_value_is_zero_sum(s in arb_position(false)) {
        let rules = Ruleset::default();
        let value = Heuristic::default().value(&rules, &s);
        prop_assert!(value > -1.0 && value < 1.0, "{value}");
        prop_assert_eq!(Heuristic::default().value(&rules, &flip(&rules, &s)), -value);
    }

    #[test]
    fn every_combination_of_both_sides_picks_reaches_its_own_position(s in arb_position(true)) {
        let game = Phalanx::default();
        let Node::Joint([athens, sparta]) = game.node(&s) else {
            return Err(TestCaseError::fail("a position with its combat pending is a joint pick"));
        };
        prop_assume!(u64::from(athens) * u64::from(sparta) <= 4096, "too many combinations to try");
        prop_assert_eq!(every_combination_resolves(&Ruleset::default(), &s), Ok(()));
    }

    #[test]
    fn the_adapter_moves_as_the_core_does(s in arb_position(false)) {
        let rules = Ruleset::default();
        let game = Phalanx::new(rules.clone());
        let mut actions = Vec::new();
        game.actions(&s, &mut actions);
        prop_assert!(actions.windows(2).all(|w| w[0].index() < w[1].index()), "in index order");
        prop_assert_eq!(actions.len(), rules.legal_actions(&s).count());
        for &a in &actions {
            let Some(next) = game.play(&s, a) else {
                return Err(TestCaseError::fail("a listed action was refused"));
            };
            let combat = rules.apply_action(&s, a).expect("a legal action");
            match game.node(&next) {
                // Picks are owed exactly when some striker has two options.
                Node::Joint(counts) => {
                    prop_assert_eq!(next, combat);
                    prop_assert!(counts != [1, 1], "a joint pick has something to pick");
                }
                Node::Move(_) | Node::Over(_) => {
                    prop_assert!(Side::BOTH.iter().all(|&side| rules.strikers(&combat).choosers(side).next().is_none()));
                    let none = Assignment::new();
                    prop_assert_eq!(Ok(next), rules.resolve_combat(&combat, &none, &none).map(|(n, _)| n));
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// At temperature 0 the one-move player makes the same choice from either side's seat.
    #[test]
    fn the_one_move_player_treats_both_sides_alike(s in arb_position(false)) {
        let rules = Ruleset::default();
        let choose = |position: &State| OneMove::new(rules.clone(), 1, 0.0).choose_action(position);
        let chosen = choose(&s).map(|a| a.map(Sym::ROT180, rules.board()));
        prop_assert_eq!(choose(&flip(&rules, &s)), chosen);
    }
}
