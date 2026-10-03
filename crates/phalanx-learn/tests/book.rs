//! Opening books (design-gumbel 9): random openings are legal and seeded, a position follows its
//! decisions, Diogenes values a position, and an opening reads as the notation writes it.

use phalanx_core::{Params, Ruleset, Side, State};
use phalanx_learn::book::{awaits_move, diogenes_value, notation, position_after, random_opening};
use phalanx_learn::record::{Decision, RecordError};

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

#[test]
fn random_openings_are_legal_seeded_and_as_long_as_asked() {
    let rules = Ruleset::default();
    for seed in 1..=5 {
        let (decisions, reached) = random_opening(&rules, seed, 6);
        assert_eq!(decisions.len(), 6, "six plies from the start never end a game");
        assert_eq!(position_after(&rules, &decisions), Ok(reached));
        assert_eq!(
            random_opening(&rules, seed, 6),
            (decisions.clone(), reached),
            "the seed decides"
        );
        assert!(
            decisions.iter().take(1).all(|d| matches!(d, Decision::Action(_))),
            "Athens moves first"
        );
    }
    let first: Vec<_> = (1..=5).map(|seed| random_opening(&rules, seed, 6).0).collect();
    assert!(first.windows(2).any(|pair| pair[0] != pair[1]), "seeds differ");
    let (none, start) = random_opening(&rules, 1, 0);
    assert!(none.is_empty());
    assert_eq!(start, rules.initial());
}

#[test]
fn an_opening_stops_where_the_game_ends() {
    // On the small board Athens wins on the centre at turn 3 at the earliest; a long opening stops there
    // or earlier, and never records a decision the rules refuse.
    let rules = small();
    for seed in 1..=20 {
        let (decisions, reached) = random_opening(&rules, seed, 40);
        assert!(decisions.len() <= 40);
        assert_eq!(position_after(&rules, &decisions), Ok(reached));
        if decisions.len() < 40 {
            assert!(reached.outcome().is_some(), "a short opening ended the game: {decisions:?}");
        }
    }
}

#[test]
fn a_position_follows_its_decisions_or_names_the_one_refused() {
    let rules = small();
    let act = |text: &str| rules.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let opening = vec![Decision::Action(act("b1-c3:N")), Decision::Action(act("e5:SW"))];
    let s = position_after(&rules, &opening).expect("a legal opening");
    assert_eq!(
        rules.show(&s).to_string(),
        "A E 3 1-0 AHa1N4* AHc1N4* AHc3N4 SHc5S4* SHd5S4* SHe5SW4* = A centre"
    );
    assert!(!awaits_move(&s), "the game is over");
    assert!(awaits_move(&rules.initial()));
    let combat: State = Ruleset::default()
        .parse("A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3")
        .expect("a position");
    assert!(!awaits_move(&combat), "picks are pending");
    let twice = vec![Decision::Action(act("b1-c3:N")), Decision::Action(act("b1-c3:N"))];
    assert_eq!(position_after(&rules, &twice), Err(RecordError::Illegal(1)));
    assert_eq!(position_after(&rules, &[Decision::Picks([0, 0])]), Err(RecordError::Illegal(0)));
}

#[test]
fn diogenes_values_a_position() {
    let rules = Ruleset::default();
    let start = rules.initial();
    let value = diogenes_value(&rules, &start, 200, 1).expect("a search");
    assert!(value.abs() < 1.0, "{value}");
    assert_eq!(diogenes_value(&rules, &start, 200, 1), Some(value), "the seed decides");
    // A finished position is worth its payoff: the small board's quick win is Athens' at turn 3.
    let small = small();
    let act = |text: &str| small.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let won =
        position_after(&small, &[Decision::Action(act("b1-c3:N")), Decision::Action(act("e5:SW"))])
            .expect("a legal opening");
    let payoff = diogenes_value(&small, &won, 10, 1).expect("a finished game needs no search");
    assert!(payoff > 0.99, "{payoff}");
    assert_eq!(won.outcome().map(|o| o.winner), Some(Some(Side::Athens)));
}

#[test]
fn an_opening_reads_as_the_notation_writes_it() {
    let rules = Ruleset::default();
    let act = |text: &str| rules.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let opening = vec![Decision::Action(act("b2-d3:N")), Decision::Action(act("f8-e6:S"))];
    assert_eq!(notation(&rules, &opening), Ok(String::from("b2-d3:N f8-e6:S")));
    assert_eq!(notation(&rules, &[]), Ok(String::new()));
    let twice = vec![Decision::Action(act("b2-d3:N")), Decision::Action(act("b2-d3:N"))];
    assert_eq!(notation(&rules, &twice), Err(RecordError::Illegal(1)));
    // Six random plies on the full board never reach a combat: six actions, a space between.
    for seed in 1..=50 {
        let (decisions, _) = random_opening(&rules, seed, 6);
        let text = notation(&rules, &decisions).expect("a legal opening");
        assert_eq!(text.split(' ').count(), 6, "{text}");
        assert!(!text.contains('['), "{text}");
    }
    // On the small board, seed 23's sixth ply is a joint pick: Athens has no striker with two targets
    // and Sparta's e3 picks d3, so the pick is written as the rules write each side's picks, in
    // brackets with a `|` between.
    let small = small();
    let (decisions, _) = random_opening(&small, 23, 6);
    assert!(matches!(decisions[5], Decision::Picks(_)), "{decisions:?}");
    assert_eq!(
        notation(&small, &decisions),
        Ok(String::from("c1-d3:N d5-c3:SW a1:SE e5-e3:SW b1-d2:NW [A:|S: e3>d3]"))
    );
}
