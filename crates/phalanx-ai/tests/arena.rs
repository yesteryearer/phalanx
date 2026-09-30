//! The arena's exact results with scripted players (design-search B5), and the same results for any
//! number of threads.

use phalanx_ai::{Arena, ArenaError, ArenaErrorKind, GameResult, OneMove, Player, Uniform};
use phalanx_core::{
    Action, Assignment, KindStats, Options, Outcome, Params, Pick, Reason, Ruleset, Side, State,
};

/// Always the first legal action, and every chooser sent front-left.
struct First(Ruleset);

impl Player for First {
    fn choose_action(&mut self, s: &State) -> Option<Action> {
        self.0.legal_actions(s).next()
    }

    fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment {
        let mut picks = Assignment::new();
        for st in self.0.strikers(s).choosers(side) {
            if let Options::Two { left, .. } = st.options {
                assert!(picks.insert(Pick { striker: st.tile, target: left }));
            }
        }
        picks
    }
}

/// The first legal action that ends on the centre, and otherwise the first; its picks are First's.
struct Rusher(Ruleset);

impl Player for Rusher {
    fn choose_action(&mut self, s: &State) -> Option<Action> {
        let board = self.0.board();
        let onto_centre = self.0.legal_actions(s).find(|a| a.to(board) == Some(board.centre()));
        onto_centre.or_else(|| self.0.legal_actions(s).next())
    }

    fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment {
        First(self.0.clone()).choose_assignment(s, side)
    }
}

/// A player that never has an action.
struct Idle;

impl Player for Idle {
    fn choose_action(&mut self, _: &State) -> Option<Action> {
        None
    }

    fn choose_assignment(&mut self, _: &State, _: Side) -> Assignment {
        Assignment::new()
    }
}

/// Radius 2, one hoplite a side of health 1, one tile from the centre.
fn skirmish() -> Ruleset {
    let base = Params::default();
    let hoplite = KindStats { max_health: 1, ..base.hoplite };
    Ruleset::new(Params { radius: 2, pieces_per_side: 1, start_row: 1, hoplite, ..base })
        .expect("a valid ruleset")
}

/// Each game's side for X, outcome and length.
fn summary(games: &[GameResult]) -> Vec<(Side, Outcome, u16)> {
    games.iter().map(|g| (g.x_side, g.outcome, g.turns)).collect()
}

#[test]
fn turning_in_place_forever_draws_at_the_round_limit() {
    // Athens only ever turns a1 between N and NE, and Sparta d8 between N and NE: no strike happens.
    let rules = Ruleset::default();
    let first = |_: u64| Box::new(First(rules.clone())) as Box<dyn Player>;
    let report = Arena { rules: rules.clone(), ..Arena::default() }.run(&first, &first).unwrap();
    let draw = Outcome { winner: None, reason: Reason::RoundLimit };
    assert_eq!(summary(&report.games), [(Side::Athens, draw, 120), (Side::Sparta, draw, 120)]);
    let t = report.tally();
    assert_eq!((t.results, t.score, t.interval, t.drawn), ([0, 2, 0], 0.5, 0.0, 2));
}

#[test]
fn the_rusher_wins_as_athens_and_loses_as_sparta() {
    let rules = skirmish();
    assert_eq!(rules.show(&rules.initial()).to_string(), "A M 1 0-0 AHb2N1* SHd4S1*");
    let rusher = |_: u64| Box::new(Rusher(rules.clone())) as Box<dyn Player>;
    let first = |_: u64| Box::new(First(rules.clone())) as Box<dyn Player>;
    let arena = Arena {
        rules: rules.clone(),
        records: true,
        names: ["rusher".into(), "first".into()],
        ..Arena::default()
    };
    let report = arena.run(&rusher, &first).unwrap();
    // As Athens: b2-c3:N strikes d4's front at 4 half-points, 2 of them from the centre, which does 1
    // against armor 1. As Sparta: after b2:NE, d4-c3:SE shows its side to b2, which strikes it for 1.
    let athens_wins = Outcome { winner: Some(Side::Athens), reason: Reason::Annihilation };
    assert_eq!(
        summary(&report.games),
        [(Side::Athens, athens_wins, 1), (Side::Sparta, athens_wins, 2)]
    );
    let t = report.tally();
    assert_eq!((t.results, t.by_side, t.endings), ([1, 0, 1], [[1, 0, 0], [0, 0, 1]], [0, 2, 0]));
    // Pair 0's seeds are seed 1's first two numbers: the rusher's, then First's.
    let header = |athens: &str, sparta: &str| {
        format!(
            "[Game \"Phalanx\"]\n\
             [Ruleset \"phalanx-custom:radius=2,pieces=1,row=1,attack=1,armor=0,health=1,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60,support=same,tally=direction\"]\n\
             [Date \"\"]\n[Athens \"{athens}\"]\n[Sparta \"{sparta}\"]\n[Clock \"off\"]\n\
             [Result \"A\"]\n[Reason \"annihilation\"]\n"
        )
    };
    let (rusher_label, first_label) =
        ("rusher seed 10451216379200822465", "first seed 13757245211066428519");
    assert_eq!(
        report.games[0].record.as_deref(),
        Some(format!("{}1. b2-c3:N xd4\n", header(rusher_label, first_label)).as_str())
    );
    assert_eq!(
        report.games[1].record.as_deref(),
        Some(format!("{}1. b2:NE\n2. d4-c3:SE xc3\n", header(first_label, rusher_label)).as_str())
    );
}

#[test]
fn a_player_without_an_action_stops_the_match() {
    let idle = |_: u64| Box::new(Idle) as Box<dyn Player>;
    let rules = Ruleset::default();
    let first = |_: u64| Box::new(First(rules.clone())) as Box<dyn Player>;
    let arena = Arena { pairs: 2, ..Arena::default() };
    assert_eq!(
        arena.run(&idle, &first),
        Err(ArenaError { game: 0, turn: 1, kind: ArenaErrorKind::NoAction })
    );
    // Now the idle player is Y, which plays Sparta in game 0 and first owes an action on turn 2. Game 1,
    // where it plays Athens and fails on turn 1, comes after.
    assert_eq!(
        arena.run(&first, &idle),
        Err(ArenaError { game: 0, turn: 2, kind: ArenaErrorKind::NoAction })
    );
}

#[test]
fn a_start_that_does_not_await_an_action_is_refused() {
    let rules = Ruleset::default();
    let combat: State = rules.parse("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1").expect("a position");
    let first = |_: u64| Box::new(First(rules.clone())) as Box<dyn Player>;
    let arena = Arena { start: Some(combat), ..Arena::default() };
    assert_eq!(
        arena.run(&first, &first),
        Err(ArenaError { game: 0, turn: 5, kind: ArenaErrorKind::Start })
    );
}

#[test]
fn the_results_do_not_depend_on_the_threads() {
    let rules = Ruleset::default();
    let one_move = |seed| Box::new(OneMove::new(rules.clone(), seed, 1.5)) as Box<dyn Player>;
    let uniform = |seed| Box::new(Uniform::new(rules.clone(), seed)) as Box<dyn Player>;
    let reports: Vec<_> = [1, 2, 3]
        .map(|threads| {
            let arena = Arena { pairs: 3, seed: 9, threads, records: true, ..Arena::default() };
            arena.run(&one_move, &uniform).unwrap()
        })
        .to_vec();
    assert_eq!(reports[0].games.len(), 6);
    assert_eq!(reports[0], reports[1]);
    assert_eq!(reports[0], reports[2]);
}
