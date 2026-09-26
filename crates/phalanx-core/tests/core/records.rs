//! Game records on random play (spec 5.6): every game, under any ruleset, prints and parses back
//! unchanged, including games cut short by time or resignation, and records copied while a combat's
//! picks are still secret.

use phalanx_core::{Assignment, Labels, Outcome, Phase, Reason, Record, Ruleset, Side};
use proptest::prelude::*;

use crate::reference::recorded;
use crate::support::rng::{SplitMix64, random_game};
use crate::support::strategies::arb_params;

/// Where a record stops following its game.
#[derive(Clone, Copy, Debug)]
enum Cut {
    /// It records the whole game.
    Never,
    /// It stops after the ply with this number, counting from 0.
    AtPly(usize),
    /// It stops at this combat with a choice to make, counting from 0, whose picks stay secret.
    AtChoice(usize),
}

proptest! {
    #[test]
    fn every_random_game_round_trips_as_a_record(
        params in arb_params(),
        seed in any::<u64>(),
        cut in prop_oneof![
            Just(Cut::Never),
            (0usize..200).prop_map(Cut::AtPly),
            (0usize..4).prop_map(Cut::AtChoice),
        ],
        ending in proptest::option::of((any::<bool>(), 0usize..3)),
    ) {
        let rules = Ruleset::new(params).unwrap();
        let labels = Labels {
            date: "2026-09-26".into(),
            athens: "Uniform, seed 1".into(),
            sparta: "Uniform, seed 2".into(),
            clock: "off".into(),
        };
        let mut record = Record::new(rules.clone(), labels, None).unwrap();
        let mut rng = SplitMix64::new(seed);
        let (mut plies, mut choices, mut stopped) = (0usize, 0usize, false);
        let end = random_game(&rules, &mut rng, |ply| {
            if stopped {
                return;
            }
            let owed = ply.picks.iter().any(|a| !a.picks().is_empty());
            stopped = match cut {
                Cut::Never => false,
                Cut::AtPly(n) => plies == n,
                Cut::AtChoice(k) => owed && choices == k,
            };
            let picks = if stopped { [Assignment::new(); 2] } else { ply.picks };
            record.push(ply.action, picks).unwrap();
            plies += 1;
            choices += usize::from(owed);
        });
        if !stopped {
            prop_assert_eq!(record.state(), &end);
            prop_assert_eq!(record.result(), end.outcome());
        } else if let (None, Some((resigned, winner))) = (record.result(), ending) {
            let winner = [Some(Side::Athens), Some(Side::Sparta), None][winner];
            let reason = if resigned && winner.is_some() { Reason::Resignation } else { Reason::Time };
            record.finish(Outcome { winner, reason }).unwrap();
        }
        let text = record.to_string();
        prop_assert_eq!(Record::parse(&text), Ok(record), "{}", text);
    }
}

/// Every reference game makes a record that prints and parses back unchanged: whole, and stopped at its
/// first combat with a choice, whose picks stay secret. The stopped records are left unfinished, lost on
/// time, or resigned, in turn.
#[test]
fn every_reference_game_round_trips_as_a_record() {
    let rules = Ruleset::default();
    let labels = Labels {
        date: "2026-09-26".into(),
        athens: "Simulator".into(),
        sparta: "Simulator".into(),
        clock: "off".into(),
    };
    let new = || Record::new(rules.clone(), labels.clone(), None).unwrap();
    let round_trip = |record: &Record| {
        assert_eq!(Record::parse(&record.to_string()).as_ref(), Ok(record), "{record}");
    };
    let (mut whole, mut stopped) = (new(), new());
    let (mut games, mut pending) = (0, 0);
    let mut plies = recorded(&rules).peekable();
    while let Some((line, ply)) = plies.next() {
        let report =
            whole.push(ply.action, ply.picks).unwrap_or_else(|e| panic!("line {line}: {e:?}"));
        assert_eq!(report, Some(ply.report), "line {line}: the record reports the engine's combat");
        if stopped.state().phase() != Phase::Combat && stopped.result().is_none() {
            let owed = ply.picks.iter().any(|a| !a.picks().is_empty());
            stopped
                .push(ply.action, if owed { [Assignment::new(); 2] } else { ply.picks })
                .unwrap();
        }
        // A game's last ply: the next one, if any, starts the next game at turn 1.
        if plies.peek().is_none_or(|(_, next)| next.before.turn() == 1) {
            assert_eq!(whole.result(), ply.after.outcome(), "line {line}");
            round_trip(&whole);
            if stopped.state().phase() == Phase::Combat {
                let ending = match pending % 3 {
                    0 => None,
                    1 => Some(Outcome { winner: Some(Side::Athens), reason: Reason::Time }),
                    _ => Some(Outcome { winner: Some(Side::Sparta), reason: Reason::Resignation }),
                };
                if let Some(outcome) = ending {
                    stopped.finish(outcome).unwrap();
                }
                pending += 1;
            }
            round_trip(&stopped);
            (whole, stopped) = (new(), new());
            games += 1;
        }
    }
    // Counted independently in games.tsv: 207 of the 250 games have a combat with a choice.
    assert_eq!((games, pending), (250, 207));
}
