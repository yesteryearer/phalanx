//! Self-play (design-achilles-v0.1 3.3, 4.1): games play to their end and replay; the seed decides the
//! game; only full searches are kept as lessons; after the sampling turns the most visited move is
//! played; resignation ends a game or is only noted; a network that stops answering stops the game; and
//! many games at once are exactly the games one at a time.
#![allow(clippy::float_cmp, reason = "the settings are pinned exactly")]

use std::thread;
use std::time::Duration;

use phalanx_ai::{Phalanx, PretendNet};
use phalanx_core::{Params, Phase, Reason, Ruleset, Side, State};
use phalanx_learn::net::{Batcher, NetEvaluator, Taken};
use phalanx_learn::record::{Decision, GameRecord, Lesson};
use phalanx_learn::selfplay::{
    Games, Judge, Resign, SelfPlayConfig, SelfPlayError, game_seed, play,
};
use phalanx_search::{Alpha, Evaluator, FirstPlay, RootNoise, SplitMix64};

mod common;
use common::{VARIED, answer, serve};

/// Every position worth `.0` to Athens, with even priors.
struct Flat(f32);

impl Evaluator<Phalanx> for Flat {
    fn value(&mut self, _: &Phalanx, _: &State) -> f32 {
        self.0
    }
}

impl Judge for Flat {}

/// A network that answers `.0` more times and then stops.
struct Failing(usize, bool);

impl Evaluator<Phalanx> for Failing {
    fn value(&mut self, _: &Phalanx, _: &State) -> f32 {
        if self.0 == 0 {
            self.1 = true;
        } else {
            self.0 -= 1;
        }
        0.0
    }
}

impl Judge for Failing {
    fn failed(&self) -> bool {
        self.1
    }
}

/// Small searches: 6 simulations for a full search and 2 for a quick one.
fn small_searches(rules: Ruleset) -> SelfPlayConfig {
    SelfPlayConfig { full: 6, quick: 2, ..SelfPlayConfig::baseline(rules) }
}

/// Checks that `record` is a whole game under `rules`: it replays to a finished position with its
/// outcome and turn, unless a side resigned, and each lesson fits its position.
fn check_game(rules: &Ruleset, record: &GameRecord, full: u32) {
    let replayed = record.replay(rules).expect("the game replays");
    let last = replayed.states.last().expect("a last position");
    if record.outcome.reason == Reason::Resignation {
        assert_eq!(last.outcome(), None);
    } else {
        assert_eq!(last.outcome(), Some(record.outcome));
    }
    assert_eq!(last.turn(), record.turns);
    for sample in &record.samples {
        let s = replayed.states[usize::try_from(sample.ply).unwrap()];
        match &sample.lesson {
            Lesson::Move(visits) => {
                assert_eq!(s.phase(), Phase::Move);
                assert_eq!(
                    visits.iter().map(|&(_, n)| n).sum::<u32>(),
                    full,
                    "a full search's visits"
                );
                assert_eq!(visits.len(), rules.legal_actions(&s).count());
            }
            Lesson::Pick { side, visits } => {
                assert_eq!(s.phase(), Phase::Combat);
                assert_eq!(visits.iter().sum::<u32>(), full);
                let choosers = rules.strikers(&s).choosers(*side).count();
                assert_eq!(visits.len(), 1 << choosers);
            }
            Lesson::Blind(mixes) => {
                assert_eq!(s.phase(), Phase::Combat);
                for (side, mix) in Side::BOTH.into_iter().zip(mixes) {
                    assert_eq!(mix.len(), 1 << rules.strikers(&s).choosers(side).count());
                    assert!((mix.iter().sum::<f64>() - 1.0).abs() < 1e-9);
                }
            }
        }
    }
}

#[test]
fn the_first_runs_settings() {
    let config = SelfPlayConfig::baseline(Ruleset::default());
    assert_eq!((config.full, config.quick, config.full_share), (800, 100, 0.25));
    assert_eq!(config.noise, Some(RootNoise { weight: 0.25, alpha: Alpha::PerOption(10.83) }));
    assert!(!config.noise_on_quick && !config.noise_on_picks && config.picks_full);
    assert_eq!((config.sample_turns, config.purify, config.resign), (16, 0.05, None));
    assert_eq!(config.search.first_play, FirstPlay::Fixed(0.0));
    assert_eq!((config.search.c_init, config.search.c_base), (1.25, 19_652.0));
    assert_eq!((config.search.even_share, config.search.table_limit), (0.1, 64));
    assert_eq!(config.check(), Ok(()));
}

#[test]
fn settings_that_cannot_play_are_refused() {
    let base = || SelfPlayConfig::baseline(Ruleset::default());
    let bad = vec![
        SelfPlayConfig { full: 0, ..base() },
        SelfPlayConfig { quick: 0, ..base() },
        SelfPlayConfig { full_share: 1.5, ..base() },
        SelfPlayConfig { purify: -0.1, ..base() },
        SelfPlayConfig {
            noise: Some(RootNoise { weight: 2.0, alpha: Alpha::Fixed(0.3) }),
            ..base()
        },
        SelfPlayConfig {
            noise: Some(RootNoise { weight: 0.25, alpha: Alpha::Fixed(0.0) }),
            ..base()
        },
        SelfPlayConfig { resign: Some(Resign { threshold: 1.5, played_out: 0.1 }), ..base() },
        SelfPlayConfig { resign: Some(Resign { threshold: 0.9, played_out: -1.0 }), ..base() },
    ];
    for config in bad {
        assert!(config.check().is_err(), "{config:?}");
    }
    let mut untried = base();
    untried.search.first_play = FirstPlay::Untried;
    assert!(untried.check().is_err());
    let good = SelfPlayConfig {
        noise: None,
        resign: Some(Resign { threshold: 0.9, played_out: 0.1 }),
        ..base()
    };
    assert_eq!(good.check(), Ok(()));
}

#[test]
fn games_play_to_their_end_and_replay() {
    let rules = Ruleset::default();
    let config = small_searches(rules.clone());
    for seed in 1..=3 {
        let record = play(&config, &mut PretendNet::default(), seed).expect("a whole game");
        assert_eq!(record.seed, seed);
        assert_ne!(record.outcome.reason, Reason::Resignation);
        assert_eq!(record.would_resign, None);
        check_game(&rules, &record, 6);
    }
}

#[test]
fn the_seed_decides_the_game() {
    let config = small_searches(Ruleset::default());
    let game = |seed| play(&config, &mut PretendNet::default(), seed).expect("a whole game");
    assert_eq!(game(4), game(4));
    assert_ne!(game(4).decisions, game(5).decisions);
}

/// The number of each kind of lesson, and of actions and picks.
fn counts(record: &GameRecord) -> ([usize; 3], [usize; 2]) {
    let mut lessons = [0; 3];
    for sample in &record.samples {
        lessons[match sample.lesson {
            Lesson::Move(_) => 0,
            Lesson::Pick { .. } => 1,
            Lesson::Blind(_) => 2,
        }] += 1;
    }
    let actions = record.decisions.iter().filter(|d| matches!(d, Decision::Action(_))).count();
    (lessons, [actions, record.decisions.len() - actions])
}

#[test]
fn only_full_searches_are_lessons() {
    let rules = Ruleset::default();
    // Every move full: a move lesson for every action, and a pick lesson for every pick.
    let all = SelfPlayConfig { full_share: 1.0, ..small_searches(rules.clone()) };
    let record = play(&all, &mut PretendNet::default(), 11).expect("a whole game");
    let ([moves, picks, blind], [actions, joint]) = counts(&record);
    assert_eq!((moves, picks + blind), (actions, joint));
    // No move full: no move lessons, and every pick still full.
    let none = SelfPlayConfig { full_share: 0.0, ..small_searches(rules.clone()) };
    let record = play(&none, &mut PretendNet::default(), 11).expect("a whole game");
    let ([moves, picks, blind], [_, joint]) = counts(&record);
    assert_eq!((moves, picks + blind), (0, joint));
    check_game(&rules, &record, 6);
    // Picks drawn as moves are: no lessons at all.
    let quick =
        SelfPlayConfig { full_share: 0.0, picks_full: false, ..small_searches(rules.clone()) };
    let record = play(&quick, &mut PretendNet::default(), 11).expect("a whole game");
    assert!(record.samples.is_empty());
    // A quarter full: some moves are lessons and some are not, and every lesson is a full search's.
    let quarter = small_searches(rules.clone());
    let mut kept = [0, 0];
    for seed in 20..24 {
        let record = play(&quarter, &mut PretendNet::default(), seed).expect("a whole game");
        let ([moves, _, _], [actions, _]) = counts(&record);
        kept[0] += moves;
        kept[1] += actions;
        check_game(&rules, &record, 6);
    }
    assert!(kept[0] > 0 && kept[0] < kept[1], "{kept:?}");
    let share =
        f64::from(u32::try_from(kept[0]).unwrap()) / f64::from(u32::try_from(kept[1]).unwrap());
    assert!((0.1..0.4).contains(&share), "a quarter or so: {share}");
}

#[test]
fn after_the_sampling_turns_the_most_visited_is_played() {
    let config =
        SelfPlayConfig { full_share: 1.0, sample_turns: 0, ..small_searches(Ruleset::default()) };
    let record = play(&config, &mut PretendNet::default(), 3).expect("a whole game");
    let mut checked = 0;
    for sample in &record.samples {
        if let Lesson::Move(visits) = &sample.lesson {
            let most = visits.iter().map(|&(_, n)| n).max().expect("some actions");
            let Decision::Action(played) = record.decisions[usize::try_from(sample.ply).unwrap()]
            else {
                panic!("a move's decision is an action")
            };
            let (_, n) = visits.iter().find(|&&(a, _)| a == played).expect("the played action");
            assert_eq!(*n, most);
            checked += 1;
        }
    }
    assert!(checked > 0);
    // While sampling, a move is drawn from the visited ones.
    let sampling =
        SelfPlayConfig { full_share: 1.0, sample_turns: 120, ..small_searches(Ruleset::default()) };
    let record = play(&sampling, &mut PretendNet::default(), 3).expect("a whole game");
    for sample in &record.samples {
        if let (Lesson::Move(visits), Decision::Action(played)) =
            (&sample.lesson, record.decisions[usize::try_from(sample.ply).unwrap()])
        {
            let (_, n) = visits.iter().find(|&&(a, _)| a == played).expect("the played action");
            assert!(*n > 0);
        }
    }
}

#[test]
fn a_lost_side_resigns_unless_the_game_is_played_out() {
    // Athens is lost everywhere: at her first move both her values are −0.9, below −0.5.
    let rules = Ruleset::default();
    let resigning = SelfPlayConfig {
        full_share: 1.0,
        resign: Some(Resign { threshold: 0.5, played_out: 0.0 }),
        ..small_searches(rules.clone())
    };
    let record = play(&resigning, &mut Flat(-0.9), 1).expect("a whole game");
    assert_eq!(record.outcome.winner, Some(Side::Sparta));
    assert_eq!(record.outcome.reason, Reason::Resignation);
    assert_eq!((record.turns, record.decisions.len(), record.would_resign), (1, 0, None));
    assert_eq!(record.samples.len(), 1, "her one full search is still a lesson");
    check_game(&rules, &record, 6);
    // Played out, the game goes on, and her first move is noted as the one she would have resigned at.
    let played_out =
        SelfPlayConfig { resign: Some(Resign { threshold: 0.5, played_out: 1.0 }), ..resigning };
    let record = play(&played_out, &mut Flat(-0.9), 1).expect("a whole game");
    assert_eq!(record.would_resign, Some((0, Side::Athens)));
    assert_ne!(record.outcome.reason, Reason::Resignation);
    check_game(&rules, &record, 6);
    // Without resignation nothing is noted.
    let off = SelfPlayConfig { resign: None, ..played_out };
    assert_eq!(play(&off, &mut Flat(-0.9), 1).expect("a whole game").would_resign, None);
}

#[test]
fn a_network_that_stops_answering_stops_the_game() {
    let config = small_searches(Ruleset::default());
    assert_eq!(play(&config, &mut Failing(30, false), 1), Err(SelfPlayError::Stopped));
}

#[test]
fn game_seeds_follow_the_arenas_rule() {
    assert_eq!(game_seed(7, 0), SplitMix64::new(7).next_u64());
    assert_eq!(game_seed(7, 3), SplitMix64::new(10).next_u64());
    assert_eq!(game_seed(u64::MAX, 1), SplitMix64::new(0).next_u64(), "it wraps");
}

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

/// Plays `games` games one at a time, each with its own network evaluator served alone.
fn one_at_a_time(config: &SelfPlayConfig, games: usize, seed: u64) -> Vec<GameRecord> {
    (0..games)
        .map(|i| {
            let batcher = Batcher::new();
            let mut net = NetEvaluator::new(batcher.join(), true);
            thread::scope(|scope| {
                let game = scope.spawn(move || {
                    let record = play(config, &mut net, game_seed(seed, i));
                    drop(net);
                    record
                });
                let closer = batcher.clone();
                scope.spawn(move || {
                    while closer.counts().0 > 0 {
                        thread::sleep(Duration::from_millis(1));
                    }
                    closer.close();
                });
                let _ = serve(&batcher, 1, &VARIED);
                game.join().expect("the game").expect("a whole game")
            })
        })
        .collect()
}

#[test]
fn many_games_at_once_are_the_games_one_at_a_time() {
    let config = SelfPlayConfig { full: 4, quick: 2, ..SelfPlayConfig::baseline(small()) };
    let games = Games::start(config.clone(), true, 5, 2, 7);
    let sizes = serve(games.batcher(), 64, &VARIED);
    assert_eq!(games.finished(), 5);
    let (records, failures) = games.finish();
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(
        records.iter().map(|r| r.seed).collect::<Vec<_>>(),
        (0..5).map(|i| game_seed(7, i)).collect::<Vec<_>>()
    );
    assert_eq!(records, one_at_a_time(&config, 5, 7));
    for record in &records {
        check_game(&small(), record, 4);
    }
    assert!(sizes.contains(&2), "both threads' requests were batched together: {sizes:?}");
}

#[test]
fn stopping_many_games_abandons_those_in_progress() {
    let config = SelfPlayConfig { full: 4, quick: 2, ..SelfPlayConfig::baseline(small()) };
    let games = Games::start(config, true, 50, 3, 1);
    let mut served = 0;
    while served < 20 {
        match games.batcher().take(8, Duration::from_millis(2)) {
            Taken::Batch(batch) => {
                answer(batch, &VARIED);
                served += 1;
            }
            Taken::Idle => {}
            Taken::Done => panic!("the games ended after {served} batches, before the stop"),
        }
    }
    games.stop();
    assert!(matches!(games.batcher().take(8, Duration::from_millis(2)), Taken::Done));
    let finished = games.finished();
    let (records, failures) = games.finish();
    assert_eq!(records.len(), finished);
    assert!(records.len() < 50);
    assert!(failures.is_empty(), "a stop is not a failure: {failures:?}");
    for record in &records {
        check_game(&small(), record, 4);
    }
}
