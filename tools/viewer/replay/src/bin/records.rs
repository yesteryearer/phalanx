//! Scratch: replays games from their text records (spec 5.6) with the engine and writes them as the replay
//! page's data: for each game its result and every turn, with the position after the action, each strike and
//! hit of its combat, the pieces that fell, and the position after.
//!
//! Usage: records <record file>...
use std::fmt::Write as _;
use std::fs;

use phalanx_core::{Action, Record, Side};

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn side(s: Side) -> &'static str {
    if s == Side::Athens { "A" } else { "S" }
}

fn kind(a: &Action) -> usize {
    match a {
        Action::Turn { .. } => 0,
        Action::Step { .. } => 1,
        Action::Stride { .. } => 2,
    }
}

fn main() {
    let mut games = Vec::new();
    for path in std::env::args().skip(1) {
        let text = fs::read_to_string(&path).expect("a record file");
        let record = Record::parse(&text).unwrap_or_else(|e| panic!("{path}: {e:?}"));
        // The record's own ruleset, from its Ruleset tag: a game is replayed under the rules it was played by.
        let rules = record.rules().clone();
        assert!(record.position().is_none(), "{path}: the game starts from the ruleset's start");
        let board = rules.board();
        let mut s = rules.initial();
        let start = rules.show(&s).to_string();
        let mut plies = Vec::new();
        for turn in record.turns() {
            let mover = side(s.to_act());
            let t = s.turn();
            let combat = rules.apply_action(&s, turn.action).expect("a legal action");
            let mid = rules.show(&combat).to_string();
            let (next, report) =
                rules.resolve_combat(&combat, &turn.picks[0], &turn.picks[1]).expect("legal picks");
            let strikes: Vec<String> = report
                .strikes()
                .iter()
                .map(|st| format!("[{},{}]", quote(&board.name(st.attacker).to_string()), quote(&board.name(st.defender).to_string())))
                .collect();
            let hits: Vec<String> = report
                .hits()
                .iter()
                .map(|h| format!("[{},{}]", quote(&board.name(h.defender).to_string()), h.damage))
                .collect();
            let removed: Vec<String> = report.removed().iter().map(|&tile| quote(&board.name(tile).to_string())).collect();
            let shown: Vec<String> = Side::BOTH
                .into_iter()
                .zip(turn.picks)
                .filter(|(_, p)| !p.picks().is_empty())
                .map(|(sd, p)| quote(&rules.show(&(sd, p)).to_string()))
                .collect();
            plies.push(format!(
                "{{\"t\":{t},\"side\":\"{mover}\",\"act\":{},\"kind\":{},\"picks\":[{}],\"mid\":{},\"strikes\":[{}],\"hits\":[{}],\"fell\":[{}],\"pos\":{}}}",
                quote(&rules.show(&turn.action).to_string()),
                kind(&turn.action),
                shown.join(","),
                quote(&mid),
                strikes.join(","),
                hits.join(","),
                removed.join(","),
                quote(&rules.show(&next).to_string()),
            ));
            s = next;
        }
        let outcome = record.result().expect("a finished game");
        assert_eq!(s.outcome(), Some(outcome), "{path}: the replay ends otherwise than the record says");
        let winner = outcome.winner.map_or("D", side);
        let reason = format!("{:?}", outcome.reason).to_lowercase();
        games.push(format!(
            "{{\"file\":{},\"rules\":{},\"athens\":{},\"sparta\":{},\"winner\":\"{winner}\",\"reason\":{},\"turns\":{},\"start\":{},\"plies\":[{}]}}",
            quote(&path),
            quote(&rules.to_string()),
            quote(&record.labels().athens),
            quote(&record.labels().sparta),
            quote(&reason),
            s.turn(),
            quote(&start),
            plies.join(","),
        ));
        eprintln!("{path}: {} turns, {winner} by {reason}", s.turn());
    }
    println!("{{\"games\":[{}]}}", games.join(","));
}
