//! S11 and S12: the session is deterministic, and no sequence of calls breaks it.

use phalanx_core::{Action, Assignment, Options, Phase, Pick, Ruleset, Side};
use phalanx_session::{Config, Next, Session, Stage, Viewer};
use proptest::prelude::*;

use crate::local;

/// One request with arbitrary, often invalid, arguments; `Play` and `Choose` also move the game on.
#[derive(Clone, Debug)]
enum Call {
    Play(u16),
    Act(u16),
    Done,
    Choose(u32),
    Assign(bool, Vec<(u8, u8)>),
    Undo,
    Look(u8),
}

fn arb_call() -> impl Strategy<Value = Call> {
    prop_oneof![
        3 => any::<u16>().prop_map(Call::Play),
        1 => (0u16..61 * 114).prop_map(Call::Act),
        3 => Just(Call::Done),
        2 => any::<u32>().prop_map(Call::Choose),
        1 => (any::<bool>(), proptest::collection::vec((0u8..61, 0u8..61), 0..3)).prop_map(|(a, p)| Call::Assign(a, p)),
        1 => Just(Call::Undo),
        1 => (0u8..3).prop_map(Call::Look),
    ]
}

/// Applies `call`, ignoring refusals: refusing is a correct answer to a bad request.
fn apply(s: &mut Session, call: &Call) {
    let rules = Ruleset::default();
    let tile = |i: u8| rules.board().tile_at(i).unwrap();
    match call {
        Call::Play(k) => {
            let n = s.legal_actions().map_or(0, Iterator::count);
            if let Some(action) =
                s.legal_actions().ok().and_then(|mut it| it.nth(usize::from(*k) % n.max(1)))
            {
                let _ = s.submit_action(action);
            }
        }
        Call::Act(i) => {
            if let Some(action) = Action::from_index(rules.board(), *i) {
                let _ = s.submit_action(action);
            }
        }
        Call::Done => {
            let _ = s.presentation_done();
        }
        Call::Choose(bits) => {
            if let Stage::Assign { owes, commits } = s.stage().clone() {
                let side =
                    if owes[0] && commits[0].is_none() { Side::Athens } else { Side::Sparta };
                let mut picks = Assignment::new();
                for (i, st) in rules.strikers(s.state()).choosers(side).enumerate() {
                    if let Options::Two { left, right } = st.options {
                        picks.insert(Pick {
                            striker: st.tile,
                            target: if (bits >> (i % 32)) & 1 == 0 { left } else { right },
                        });
                    }
                }
                let _ = s.submit_assignment(side, picks);
            }
        }
        Call::Assign(athens, pairs) => {
            let mut picks = Assignment::new();
            for &(a, b) in pairs {
                picks.insert(Pick { striker: tile(a), target: tile(b) });
            }
            let _ = s.submit_assignment(if *athens { Side::Athens } else { Side::Sparta }, picks);
        }
        Call::Undo => {
            let _ = s.undo();
        }
        Call::Look(v) => {
            let viewer = [Viewer::Both, Viewer::Side(Side::Athens), Viewer::Side(Side::Sparta)]
                [usize::from(*v)];
            let _ = (s.view(viewer), s.record());
        }
    }
}

/// Whether the stage and the core position agree: who may act, and whether a combat is pending.
fn agrees(s: &Session) -> bool {
    let state = s.state();
    match s.stage() {
        Stage::Move(side) => state.phase() == Phase::Move && *side == state.to_act(),
        Stage::Presenting(Next::Move) => state.phase() == Phase::Move,
        Stage::Presenting(Next::Assign) | Stage::Assign { .. } => state.phase() == Phase::Combat,
        Stage::Over(outcome) => state.outcome() == Some(*outcome),
    }
}

fn reference_positions() -> Vec<&'static str> {
    include_str!("../../../../tests/reference/positions.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').nth(2))
        .collect()
}

proptest! {
    /// Any sequence of calls, valid or not, from the start or a reference position: nothing panics, the
    /// stage always agrees with the core, and the same calls give the same record and views.
    #[test]
    fn every_call_sequence_is_safe_and_deterministic(
        start in proptest::option::of(0usize..1_945),
        calls in proptest::collection::vec(arb_call(), 0..120),
    ) {
        let position = start.map(|i| reference_positions()[i].to_string());
        let config = Config { position, ..local() };
        let (mut a, mut b) = (Session::new(config.clone()).unwrap(), Session::new(config).unwrap());
        for call in &calls {
            apply(&mut a, call);
            apply(&mut b, call);
            prop_assert!(agrees(&a), "{:?} after {:?}", a.stage(), call);
        }
        prop_assert_eq!(a.record(), b.record());
        prop_assert_eq!(a.view(Viewer::Both), b.view(Viewer::Both));
    }
}
