//! S7: a side never sees the other side's picks before the reveal.

use phalanx_core::{Assignment, Options, Pick, Ruleset, Side, State};
use phalanx_session::{Config, Seen, Session, Viewer};

use crate::{Q39, act, local, picks};

#[test]
fn a_side_sees_that_the_other_locked_in_but_not_what_it_chose() {
    let rules = Ruleset::default();
    let q39: State = rules.parse(Q39).unwrap();
    let with = |text: &str| {
        let mut s = Session::new(Config { position: Some(Q39.into()), ..local() }).unwrap();
        s.submit_action(act("g5-g6:NW")).unwrap();
        s.presentation_done().unwrap();
        s.submit_assignment(Side::Athens, picks(text)).unwrap();
        s
    };
    let (f6, g7) = (with("A: g6>f6"), with("A: g6>g7"));
    let sparta = f6.view(Viewer::Side(Side::Sparta));
    assert_eq!(
        sparta,
        g7.view(Viewer::Side(Side::Sparta)),
        "Sparta's view does not depend on Athens' picks"
    );
    assert_eq!(
        sparta.stage,
        Seen::Assign { owes: [true, true], locked: [true, false], commits: [None, None] }
    );
    let athens = Seen::Assign {
        owes: [true, true],
        locked: [true, false],
        commits: [Some(picks("A: g6>f6")), None],
    };
    assert_eq!(f6.view(Viewer::Side(Side::Athens)).stage, athens);
    assert_eq!(f6.view(Viewer::Both).stage, athens);
    // The combat being chosen in is public: both sides see the move's preview.
    assert_eq!(sparta.combat, Some(rules.preview(&q39, act("g5-g6:NW")).unwrap()));
}

/// Every assignment `side` could lock in for the pending combat: each chooser strikes left or right.
fn every_assignment(state: &State, side: Side) -> Vec<Assignment> {
    let rules = Ruleset::default();
    let choosers: Vec<(phalanx_core::Tile, [phalanx_core::Tile; 2])> = rules
        .strikers(state)
        .choosers(side)
        .filter_map(|st| match st.options {
            Options::Two { left, right } => Some((st.tile, [left, right])),
            Options::One(_) => None,
        })
        .collect();
    (0..1u32 << choosers.len())
        .map(|bits| {
            let mut a = Assignment::new();
            for (i, (striker, targets)) in choosers.iter().enumerate() {
                a.insert(Pick { striker: *striker, target: targets[((bits >> i) & 1) as usize] });
            }
            a
        })
        .collect()
}

/// Random play almost never has both sides choosing at once, but the reference games do: 18 of their
/// 15,341 combats. In each, whatever one side locks in, the other side's view stays the same. The games
/// began from v1's start, six a side.
#[test]
fn no_view_depends_on_the_others_pending_picks() {
    const V1_START: &str = "A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4";
    let mut before = V1_START.to_string();
    let (mut game, mut checked) = ("", 0);
    for line in include_str!("../../../../tests/reference/games.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols[0] != game {
            game = cols[0];
            before = V1_START.to_string();
        }
        if !cols[4].is_empty() && !cols[5].is_empty() {
            let mut s = Session::new(Config { position: Some(before.clone()), ..local() }).unwrap();
            s.submit_action(act(cols[3])).unwrap();
            s.presentation_done().unwrap();
            for (side, other) in [(Side::Athens, Side::Sparta), (Side::Sparta, Side::Athens)] {
                let views: Vec<_> = every_assignment(s.state(), side)
                    .into_iter()
                    .map(|a| {
                        let mut t = s.clone();
                        t.submit_assignment(side, a).unwrap();
                        t.view(Viewer::Side(other))
                    })
                    .collect();
                assert!(views.len() >= 2 && views.windows(2).all(|w| w[0] == w[1]), "{line}");
            }
            checked += 1;
        }
        before = cols[7].to_string();
    }
    assert_eq!(checked, 18);
}
