//! Game records on random play (spec 5.6): every game, under any ruleset, prints and parses back
//! unchanged, including games cut short by time or resignation, and records copied while a combat's
//! picks are still secret; and without its marks (spec 5.4), as records written before them, it replays
//! the same.

use phalanx_core::{Assignment, Labels, Outcome, Reason, Record, Ruleset, Side};
use proptest::prelude::*;

use crate::support::rng::{SplitMix64, random_game};
use crate::support::strategies::arb_params;

/// The text with each turn line's marks taken off, as records written before the marks have it.
fn without_marks(text: &str) -> String {
    text.lines()
        .map(|line| {
            let mut words: Vec<&str> = line.split(' ').collect();
            while !line.starts_with('[')
                && words.len() > 2
                && words.last().is_some_and(|w| w.starts_with('x') || w.starts_with('+'))
            {
                words.pop();
            }
            words.join(" ") + "\n"
        })
        .collect()
}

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
        prop_assert_eq!(Record::parse(&text), Ok(record.clone()), "{}", text);
        prop_assert_eq!(Record::parse(&without_marks(&text)), Ok(record), "{}", text);
    }
}
