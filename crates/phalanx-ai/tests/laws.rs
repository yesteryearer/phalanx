//! Laws the players, the adapter and the leaf value obey on random positions (design-search A2, A4, B3,
//! B4, 4): picks always fit, both sides are treated alike, the adapter's joint picks cover every
//! combination of both sides' picks, and the evaluation matches its plain computation. Diogenes v0.2's
//! filter matches its plain definition and treats both sides alike (design-v3-diogenes-v0.2 M3).
#![allow(clippy::float_cmp, reason = "negation is exact, so the values must be equal exactly")]

use std::fmt::Write as _;

use phalanx_ai::{Heuristic, OneMove, Phalanx, Player, Terms, score, stand_in, terms};
use phalanx_core::{
    Assignment, Board, Dir, Facing, Options, Phase, Pick, Piece, Ruleset, Side, State, Sym,
    Symmetric, Tile,
};
use phalanx_search::{Game, Node, Player as Seat, SplitMix64};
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

/// The seat of `side`: Athens is the first player.
fn seat(side: Side) -> Seat {
    if side == Side::Athens { Seat::First } else { Seat::Second }
}

/// Whether `mine`, `side`'s picks, deal damage to an enemy piece in the combat pending in `s`, against
/// `theirs`, the other side's.
fn hurts(rules: &Ruleset, s: &State, side: Side, mine: &Assignment, theirs: &Assignment) -> bool {
    let (athens, sparta) = if side == Side::Athens { (mine, theirs) } else { (theirs, mine) };
    let (_, report) = rules.resolve_combat(s, athens, sparta).expect("picks that fit");
    report
        .hits()
        .iter()
        .any(|h| h.damage > 0 && s.piece_at(h.defender).is_some_and(|(owner, _)| owner != side))
}

/// Which side's piece stands on each tile, by tile index.
type Owners = [Option<Side>; 256];

/// Section 7's terms from `side`'s view, computed plainly, as the evaluation computed them before
/// design-search 4's optimisation: each view on its own, every distance from the board's coordinates,
/// and each tile's six neighbours searched for an enemy. The evaluation must match it exactly.
fn plain_terms(rules: &Ruleset, s: &State, side: Side) -> Terms {
    let board = rules.board();
    let mut owners: Owners = [None; 256];
    for who in Side::BOTH {
        for p in s.pieces(who) {
            owners[usize::from(p.tile.index())] = Some(who);
        }
    }
    let centre = board.centre();
    let owner = |t: Tile| owners[usize::from(t.index())];
    let mut t = Terms::default();
    for (i, who) in [side, side.other()].into_iter().enumerate() {
        let army = s.pieces(who);
        let count = |n: usize| u8::try_from(n).unwrap_or(u8::MAX);
        t.pieces[i] = count(army.len());
        t.health[i] = army.iter().map(|p| u16::from(p.health)).sum();
        t.exposure[i] = army.iter().map(|&p| plain_exposure(board, &owners, who, p)).sum();
        t.points[i] = s.points(who);
        t.adjacent[i] =
            count(army.iter().filter(|p| plain_distance(board, p.tile, centre) == 1).count());
        t.centre_distance[i] =
            army.iter().map(|p| plain_distance(board, p.tile, centre)).min().unwrap_or(0);
    }
    for wall in rules.walls(s) {
        match owner(wall.left) {
            Some(members) if members == side => t.walls[0] += 1,
            Some(_) => t.walls[1] += 1,
            None => {}
        }
    }
    t.centre = match owner(centre) {
        Some(on) if on == side => 1,
        Some(_) => -1,
        None => 0,
    };
    let theirs = s.pieces(side.other());
    t.nearest = s
        .pieces(side)
        .iter()
        .map(|p| {
            theirs
                .iter()
                .map(|e| u16::from(plain_distance(board, p.tile, e.tile)))
                .min()
                .unwrap_or(0)
        })
        .sum();
    t
}

/// The number of steps between two tiles of `board`.
fn plain_distance(board: &Board, a: Tile, b: Tile) -> u8 {
    let ((q1, r1), (q2, r2)) =
        (board.coords(a).unwrap_or_default(), board.coords(b).unwrap_or_default());
    let (dq, dr) = (i16::from(q2) - i16::from(q1), i16::from(r2) - i16::from(r1));
    u8::try_from(dq.abs().max(dr.abs()).max((dq + dr).abs())).unwrap_or(u8::MAX)
}

/// The piece's exposure: its empty on-board tiles in slots 0 to 3, its sides and rear, that stand next
/// to an enemy piece.
fn plain_exposure(board: &Board, owners: &Owners, side: Side, p: Piece) -> u8 {
    let owner = |t: Tile| owners[usize::from(t.index())];
    let next_to_enemy = |t: Tile| {
        Dir::ALL
            .iter()
            .any(|&d| board.neighbour(t, d).is_some_and(|n| owner(n) == Some(side.other())))
    };
    let mut exposed = 0;
    for slot in 0..4 {
        if let Some(t) = board.neighbour(p.tile, Dir::new(p.facing.index() + slot))
            && owner(t).is_none()
            && next_to_enemy(t)
        {
            exposed += 1;
        }
    }
    exposed
}

/// Checks the evaluation at `s` against its plain computation: the terms from both sides' views, and a
/// game not yet over's heuristic value, `softsign(((score(A) − score(S)) / 2 + hold) / 24)`, where hold is
/// ±12.5 for the side that holds the centre by the scoring rule.
fn matches_plain_computation(rules: &Ruleset, s: &State) -> Result<(), String> {
    let [athens, sparta] = Side::BOTH.map(|side| plain_terms(rules, s, side));
    for (side, plain) in Side::BOTH.into_iter().zip([athens, sparta]) {
        let fast = terms(rules, s, side);
        if fast != plain {
            return Err(format!("{side:?}'s terms: {fast:?}, plainly {plain:?}"));
        }
    }
    if s.outcome().is_none() {
        let hold = if rules.holds_centre(s, Side::Athens) {
            12.5
        } else if rules.holds_centre(s, Side::Sparta) {
            -12.5
        } else {
            0.0
        };
        let y = ((score(&athens) - score(&sparta)) / 2.0 + hold) / 24.0;
        #[expect(clippy::cast_possible_truncation, reason = "the value rounds to f32 as it does")]
        let plain = (y / (1.0 + y.abs())) as f32;
        let fast = Heuristic::default().value(rules, s);
        if fast != plain {
            return Err(format!("the value: {fast}, plainly {plain}"));
        }
    }
    Ok(())
}

/// Along 100 uniformly random games, every position the search could meet, those with a combat pending
/// included, is evaluated exactly as the plain computation does.
#[test]
fn the_evaluation_matches_its_plain_computation_along_random_games() {
    let game = Phalanx::default();
    let rules = game.rules();
    let mut rng = SplitMix64::new(4);
    let mut actions = Vec::new();
    let draw = |rng: &mut SplitMix64, n: u32| {
        u32::try_from(rng.below(u64::from(n))).expect("below a u32 count")
    };
    let mut checked = 0;
    for _ in 0..100 {
        let mut s = rules.initial();
        loop {
            matches_plain_computation(rules, &s)
                .unwrap_or_else(|e| panic!("{}: {e}", rules.show(&s)));
            checked += 1;
            s = match game.node(&s) {
                Node::Over(_) => break,
                Node::Move(_) => {
                    game.actions(&s, &mut actions);
                    let count = u32::try_from(actions.len()).expect("a u32 count");
                    let action = actions[usize::try_from(draw(&mut rng, count)).expect("an index")];
                    game.play(&s, action).expect("a listed action")
                }
                Node::Joint([athens, sparta]) => game
                    .play_joint(&s, [draw(&mut rng, athens), draw(&mut rng, sparta)])
                    .expect("offered picks"),
            };
        }
    }
    assert!(checked > 5_000, "only {checked} positions");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn a_playout_ends_with_a_payoff_and_its_seed_repeats_it(
        s in any::<bool>().prop_flat_map(arb_position),
        seed in any::<u64>(),
    ) {
        let game = Phalanx::default();
        let payoff = game.playout(&s, &mut SplitMix64::new(seed));
        // A draw is 0, and a win or loss by turn 120 is worth 0.988 to 1 either way.
        prop_assert!(matches!(payoff, Some(v) if v == 0.0 || (0.988..1.0).contains(&v.abs())), "{:?}", payoff);
        prop_assert_eq!(game.playout(&s, &mut SplitMix64::new(seed)), payoff);
    }

    #[test]
    fn the_evaluation_matches_its_plain_computation(
        s in any::<bool>().prop_flat_map(arb_position)
    ) {
        prop_assert_eq!(matches_plain_computation(&Ruleset::default(), &s), Ok(()));
    }

    /// Diogenes v0.2's filter as the design states it, computed plainly from every pair of assignments:
    /// where exactly one of a side's assignments deals damage to an enemy, every option plays it, and
    /// otherwise every option plays itself. Whether an assignment deals damage never depends on the other
    /// side's picks, which is why the filter judges each side on its own.
    #[test]
    fn the_free_damage_filter_matches_its_plain_definition(s in arb_position(true)) {
        let rules = Ruleset::default();
        let game = Phalanx::with_free_damage(rules.clone());
        for side in Side::BOTH {
            let [mine, theirs] = [side, side.other()].map(|who| every_assignment(&rules, &s, who));
            prop_assume!(mine.len() * theirs.len() <= 256, "too many pairs to try");
            for a in &mine {
                let first = hurts(&rules, &s, side, a, &theirs[0]);
                prop_assert!(theirs.iter().all(|b| hurts(&rules, &s, side, a, b) == first));
            }
            let damaging: Vec<&Assignment> =
                mine.iter().filter(|a| hurts(&rules, &s, side, a, &theirs[0])).collect();
            for option in 0..u32::try_from(mine.len()).expect("a count of options") {
                let own = game.assignment(&s, side, option).expect("an option of the side");
                let picked = game.filter_pick(&s, seat(side), option);
                let played = game.assignment(&s, side, picked).expect("an option of the side");
                let expected = if let [only] = damaging[..] { *only } else { own };
                prop_assert_eq!(played, expected);
            }
        }
    }

    /// Diogenes v0.2's filter picks the same from either side's seat: in the flipped position, each
    /// option's flipped counterpart plays the flipped assignment.
    #[test]
    fn the_free_damage_filter_treats_both_sides_alike(s in arb_position(true)) {
        let rules = Ruleset::default();
        let board = rules.board();
        let game = Phalanx::with_free_damage(rules.clone());
        let flipped = flip(&rules, &s);
        for side in Side::BOTH {
            let count = u32::try_from(every_assignment(&rules, &s, side).len()).expect("a count");
            prop_assume!(count <= 16, "too many options to match up");
            let at = |position: &State, who: Side, option: u32| {
                game.assignment(position, who, option).expect("an option of the side")
            };
            for option in 0..count {
                let played = at(&s, side, game.filter_pick(&s, seat(side), option));
                let mirrored = at(&s, side, option).map(Sym::ROT180, board);
                let there = (0..count)
                    .find(|&o| at(&flipped, side.other(), o) == mirrored)
                    .expect("the flipped position offers the flipped assignment");
                let picked = game.filter_pick(&flipped, seat(side.other()), there);
                prop_assert_eq!(at(&flipped, side.other(), picked), played.map(Sym::ROT180, board));
            }
        }
    }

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
