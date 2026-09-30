//! Games against the computer (design-m2-m3 section 3.3, X5): Diogenes plays one side, the human sees
//! only their own, and the computer decides when `next_wake` says it is due and `wake` runs.
#![allow(clippy::float_cmp, reason = "next_wake is exactly 0 while the computer is due")]

use phalanx_wasm::{Authority, Out, Refusal};

const DATE: &str = "2026-09-27";

/// The worked example (spec 3.9), Athens to move.
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

/// A game against Diogenes at `simulations`, the human playing `human`.
fn against(human: &str, seed: f64, simulations: u32, position: Option<&str>) -> Authority {
    let mut a = Authority::default();
    let out =
        a.new_computer_game(DATE.into(), human, seed, simulations, position.map(String::from));
    assert_eq!(out.reply, Ok("null".into()), "{out:?}");
    a
}

/// The type of each event, in order.
fn kinds(out: &Out) -> Vec<&str> {
    fn kind(event: &str) -> Option<&str> {
        event.strip_prefix(r#"{"type":""#)?.split('"').next()
    }
    out.events.iter().map(|e| kind(e).unwrap_or("?")).collect()
}

fn refused(code: &'static str, message: &str) -> Out {
    Out { reply: Err(Refusal { code, message: message.into() }), events: Vec::new() }
}

/// The record's text, from the export's JSON string.
fn record(a: &Authority) -> String {
    a.export_record().reply.expect("a record").replace(r#"\""#, "\"").replace(r"\n", "\n")
}

/// Every text between `start` and the next `end` in `text`, in order.
fn between<'a>(text: &'a str, start: &str, end: char) -> Vec<&'a str> {
    text.match_indices(start)
        .filter_map(|(at, _)| {
            let rest = &text[at + start.len()..];
            rest.find(end).map(|stop| &rest[..stop])
        })
        .collect()
}

/// The stage's kind in a view event.
fn stage(view: &str) -> &str {
    between(view, r#""stage":{"kind":""#, '"').first().copied().unwrap_or("?")
}

#[test]
fn a_game_against_diogenes_shows_the_humans_side_and_names_both_players() {
    let mut a = Authority::default();
    let out = a.new_computer_game(DATE.into(), "A", 12345.0, 50, None);
    assert_eq!(kinds(&out), ["view"]);
    assert!(out.events[0].starts_with(r#"{"type":"view","view":{"you":"A","#), "{}", out.events[0]);
    assert!(
        out.events[0].ends_with(r#""undoable":false}}"#),
        "no taking back against the computer"
    );
    assert!(a.next_wake().is_nan(), "Athens, the human, moves first: nothing is due");
    assert_eq!(kinds(&a.wake()), Vec::<&str>::new(), "waking early does nothing");
    let text = record(&a);
    assert!(
        text.contains(
            "[Athens \"Human\"]\n[Sparta \"Computer: diogenes:v=0.2:sims=50, seed 12345\"]\n"
        ),
        "{text}"
    );
    assert_eq!(a.undo(), refused("undo-unavailable", "moves cannot be taken back in this game"));
}

/// The browser's Diogenes is v0.2, who takes free damage at a pick (design-v3-diogenes-v0.2 D1). Sparta's
/// e6 faces e5's front, armor 1, for 0, and d5's side, armor 0, for 1. At one simulation his search has
/// tried only its first option, e5, which is what v0.1 plays; v0.2's filter plays d5, at every seed.
#[test]
fn diogenes_takes_the_free_damage() {
    for seed in [1.0, 7.0, 12_345.0] {
        let mut a = against("A", seed, 1, Some("A M 5 0-0 AHa1N4 AHd5NW4 AHe5N4 SHe6S4"));
        assert_eq!(a.submit_action("a1:NE").reply, Ok("null".into()));
        let _ = a.presentation_done();
        assert_eq!(a.next_wake(), 0.0, "seed {seed}: Sparta owes its pick");
        let _ = a.wake();
        let text = record(&a);
        assert!(text.contains("5. a1:NE [S: e6>d5]"), "seed {seed}: {text}");
    }
}

#[test]
fn diogenes_moves_when_its_turn_comes() {
    let mut a = against("S", 7.0, 50, None);
    assert_eq!(a.next_wake(), 0.0, "Athens is the computer's, and moves first");
    let out = a.wake();
    assert_eq!(kinds(&out), ["played", "reveal", "view"], "a quiet opening move");
    assert!(out.events[0].starts_with(r#"{"type":"played","side":"A","#), "{}", out.events[0]);
    assert_eq!(stage(&out.events[2]), "presenting");
    assert!(a.next_wake().is_nan(), "the interface shows the move first");
    let out = a.presentation_done();
    assert!(out.events[0].contains(r#""stage":{"kind":"move","side":"S"}"#), "{}", out.events[0]);
    assert!(a.next_wake().is_nan(), "now the human moves");
    assert!(record(&a).contains("\n1. "), "the computer's move is in the record");
}

#[test]
fn the_human_cannot_play_for_diogenes() {
    let mut a = against("S", 7.0, 50, None);
    assert_eq!(
        a.submit_action("c2-c3:N"),
        refused("not-your-side", "Athens is the computer's side")
    );
    let mut a = against("A", 7.0, 50, Some(Q39));
    assert_eq!(a.submit_action("g5-g6:NW").reply, Ok("null".into()));
    assert_eq!(a.presentation_done().reply, Ok("null".into()));
    assert_eq!(
        a.submit_assignment("S", &[6, 4]),
        refused("not-your-side", "Sparta is the computer's side")
    );
    assert_eq!(a.submit_assignment("X", &[]).reply.map_err(|r| r.code), Err("bad-request"));
}

#[test]
fn diogenes_picks_in_secret_and_the_reveal_waits_for_the_human() {
    let mut a = against("A", 7.0, 200, Some(Q39));
    assert_eq!(a.submit_action("g5-g6:NW").reply, Ok("null".into()));
    let out = a.presentation_done();
    assert!(
        out.events[0]
            .contains(r#""owes":[true,true],"locked":[false,false],"commits":[null,null]"#),
        "{}",
        out.events[0]
    );
    assert_eq!(a.next_wake(), 0.0, "Sparta owes its picks");
    let out = a.wake();
    assert_eq!(kinds(&out), ["view"], "no reveal before the human locks in");
    assert!(
        out.events[0].contains(r#""locked":[false,true],"commits":[null,null]"#),
        "the human sees that Sparta has locked in, not what it picked: {}",
        out.events[0]
    );
    assert!(a.next_wake().is_nan(), "the computer has done its part");
    let out = a.submit_assignment("A", &[5, 9]);
    assert_eq!(kinds(&out), ["reveal", "view"]);
    let text = record(&a);
    assert!(text.contains("23. g5-g6:NW [A: g6>f6] [S: e5>"), "{text}");
}

/// The first legal action, and for each of the human's strikers with two targets its front-left one.
fn first_action(a: &Authority) -> String {
    let reply = a.legal_actions(None).reply.expect("legal actions");
    between(&reply, r#""n":""#, '"')[0].to_string()
}

fn front_left_picks(view: &str, human: &str) -> Vec<u32> {
    let combat = view.split(r#""combat":"#).nth(1).expect("a combat");
    let sides: Vec<(u32, &str)> = between(combat, r#"{"id":"#, ',')
        .into_iter()
        .zip(between(combat, r#","side":""#, '"'))
        .map(|(id, side)| (id.parse().expect("an id"), side))
        .collect();
    let options = combat.split(r#""options":"#).nth(1).expect("options");
    let strikers = between(options, r#"{"striker":"#, ',');
    let targets = between(options, r#""targets":[{"attacker":"#, '}');
    strikers
        .into_iter()
        .zip(targets)
        .filter_map(|(striker, first)| {
            let striker: u32 = striker.parse().expect("a striker");
            let mine = sides.iter().any(|&(id, side)| id == striker && side == human);
            let target = between(first, r#""defender":"#, ',')[0].parse().expect("a target");
            mine.then_some([striker, target])
        })
        .flatten()
        .collect()
}

/// Plays a whole game: the human takes the first legal action and front-left targets, and the computer
/// plays whenever it is due. Returns the record.
fn whole_game(human: &str, seed: f64) -> String {
    let mut a = Authority::default();
    let first = a.new_computer_game(DATE.into(), human, seed, 20, None);
    let mut view = first.events[0].clone();
    let mut last = a.export_record().reply.expect("a record");
    for _ in 0..2_000 {
        let out = if a.next_wake() == 0.0 {
            a.wake()
        } else {
            match stage(&view) {
                "presenting" => a.presentation_done(),
                "move" => a.submit_action(&first_action(&a)),
                "assign" => a.submit_assignment(human, &front_left_picks(&view, human)),
                "over" => return record(&a),
                other => panic!("stage {other} in {view}"),
            }
        };
        assert_eq!(out.reply, Ok("null".into()), "{out:?}");
        if let Some(v) = out.events.iter().rev().find(|e| e.starts_with(r#"{"type":"view""#)) {
            view.clone_from(v);
        }
        last = a.export_record().reply.expect("a record");
    }
    panic!("the game did not end: {last}");
}

#[test]
fn a_whole_game_against_diogenes_ends_and_the_same_seed_repeats_it() {
    for human in ["A", "S"] {
        let first = whole_game(human, 99.0);
        assert!(first.contains("[Result \"") && !first.contains("[Result \"*\"]"), "{first}");
        assert_eq!(whole_game(human, 99.0), first, "{human}: the same seed, the same game");
    }
}

#[test]
fn bad_settings_are_refused_and_leave_the_game_as_it_was() {
    let mut a = against("A", 1.0, 50, None);
    let before = a.export_record();
    let bad = |code: &'static str, message: &str| refused(code, message);
    assert_eq!(
        a.new_computer_game(DATE.into(), "X", 1.0, 50, None),
        bad("bad-request", "\"X\" is not a side")
    );
    for seed in [-1.0, 1.5, 9_007_199_254_740_992.0, f64::NAN] {
        assert_eq!(
            a.new_computer_game(DATE.into(), "A", seed, 50, None),
            bad("bad-config", "the seed is not a whole number from 0 to 2^53 − 1"),
            "{seed}"
        );
    }
    for simulations in [0, 1_000_001] {
        assert_eq!(
            a.new_computer_game(DATE.into(), "A", 1.0, simulations, None),
            bad("bad-config", "Diogenes' budget is not from 1 to 1,000,000 simulations"),
            "{simulations}"
        );
    }
    assert_eq!(a.export_record(), before);
}

#[test]
fn a_local_game_after_one_against_the_computer_shows_both_sides_again() {
    let mut a = against("S", 7.0, 50, None);
    let out = a.new_game(DATE.into(), None);
    assert!(out.events[0].starts_with(r#"{"type":"view","view":{"you":"both","#));
    assert!(a.next_wake().is_nan(), "no computer in a local game");
    assert_eq!(a.submit_action("c2-c3:N").reply, Ok("null".into()));
}
