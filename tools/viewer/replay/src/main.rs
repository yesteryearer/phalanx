//! Scratch: replays a self-play games file with the engine and writes its games as the replay page's
//! data. For each game, its result and every turn: the position after the action, each strike and hit of
//! its combat, the pieces that fell, and the position after. Where the turn's search was kept, also its
//! value to Athens and every option with its visits (at a blind pick, each side's average mix), and the
//! sample's index in the file, which is its index in a store loaded from the file.
//!
//! Usage: replay <games file> <players' label>
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;

use phalanx_ai::Phalanx;
use phalanx_core::{Action, Assignment, AssignmentError, Ruleset, Side, State};
use phalanx_learn::record::{Decision, Lesson, read_file};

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

/// 0 for a turn in place, 1 for a step, 2 for a two-tile step.
fn kind(a: &Action) -> usize {
    match a {
        Action::Turn { .. } => 0,
        Action::Step { .. } => 1,
        Action::Stride { .. } => 2,
    }
}

/// A side's option at a combat, as the notation writes its picks.
fn option_name(rules: &Ruleset, game: &Phalanx, combat: &State, sd: Side, option: u32) -> String {
    match game.assignment(combat, sd, option) {
        Some(picks) => rules.show(&(sd, picks)).to_string(),
        None => panic!("{sd:?} has no option {option}"),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("a games file");
    let label = args.next().unwrap_or_else(|| "achilles".to_string());
    let (rules, records) =
        read_file(&fs::read(&path).expect("the games file")).expect("a whole games file");
    let game = Phalanx::new(rules.clone());
    let board = rules.board();
    let mut games = Vec::new();
    // The index of each game's first sample in the file.
    let mut first_sample = 0usize;
    for (n, record) in records.iter().enumerate() {
        let by_ply: HashMap<u32, usize> =
            record.samples.iter().enumerate().map(|(i, sample)| (sample.ply, i)).collect();
        let mut s = rules.initial();
        let start = rules.show(&s).to_string();
        let mut plies = Vec::new();
        let mut decisions = record.decisions.iter();
        let mut ply = 0u32;
        let mut kept = 0usize;
        while let Some(decision) = decisions.next() {
            let Decision::Action(action) = *decision else {
                panic!("game {n}: picks where an action belongs")
            };
            let move_ply = ply;
            ply += 1;
            let mover = side(s.to_act());
            let t = s.turn();
            let search = match by_ply.get(&move_ply) {
                None => "null".to_string(),
                Some(&i) => {
                    kept += 1;
                    let sample = &record.samples[i];
                    // A move's lesson: the visits, and under the Gumbel rules the improved policy too.
                    let (visits, target): (Vec<(Action, u32)>, Option<Vec<f32>>) = match &sample.lesson {
                        Lesson::Move(visits) => (visits.clone(), None),
                        Lesson::Improved(options) => (
                            options.iter().map(|&(a, v, _)| (a, v)).collect(),
                            Some(options.iter().map(|&(_, _, p)| p).collect()),
                        ),
                        _ => panic!("game {n}: a move's sample is not a move's lesson"),
                    };
                    assert!(visits.iter().any(|(a, _)| *a == action), "the move played is not among the options");
                    let moves: Vec<String> = visits
                        .iter()
                        .map(|(a, v)| format!("[{},{},{}]", quote(&rules.show(a).to_string()), v, kind(a)))
                        .collect();
                    let target = target.map_or(String::from("null"), |t| {
                        format!("[{}]", t.iter().map(|p| format!("{p:.6}")).collect::<Vec<_>>().join(","))
                    });
                    format!(
                        "{{\"sample\":{},\"value\":{:.5},\"moves\":[{}],\"target\":{}}}",
                        first_sample + i,
                        sample.value,
                        moves.join(","),
                        target
                    )
                }
            };
            let combat = rules.apply_action(&s, action).expect("a legal action");
            let mid = rules.show(&combat).to_string();
            let none = Assignment::new();
            let mut pick_search = "null".to_string();
            let (picks, (next, report)) = match rules.resolve_combat(&combat, &none, &none) {
                Ok(done) => ([Assignment::new(), Assignment::new()], done),
                Err(AssignmentError::Missing { .. }) => {
                    let Some(Decision::Picks([a, b])) = decisions.next() else {
                        panic!("game {n}: a combat without its picks")
                    };
                    let pick_ply = ply;
                    ply += 1;
                    if let Some(&i) = by_ply.get(&pick_ply) {
                        kept += 1;
                        let sample = &record.samples[i];
                        pick_search = match &sample.lesson {
                            Lesson::Pick { side: sd, visits }
                            | Lesson::PickImproved { side: sd, visits, .. } => {
                                let options: Vec<String> = (0u32..)
                                    .zip(visits)
                                    .map(|(o, v)| {
                                        format!("[{},{}]", quote(&option_name(&rules, &game, &combat, *sd, o)), v)
                                    })
                                    .collect();
                                let played = if *sd == Side::Athens { *a } else { *b };
                                format!(
                                    "{{\"sample\":{},\"value\":{:.5},\"kind\":\"pick\",\"side\":\"{}\",\"played\":{},\"options\":[{}]}}",
                                    first_sample + i,
                                    sample.value,
                                    side(*sd),
                                    played,
                                    options.join(",")
                                )
                            }
                            Lesson::Blind([athens, sparta]) => {
                                let list = |sd: Side, mix: &Vec<f64>| -> String {
                                    (0u32..)
                                        .zip(mix)
                                        .map(|(o, w)| {
                                            format!(
                                                "[{},{:.4}]",
                                                quote(&option_name(&rules, &game, &combat, sd, o)),
                                                w
                                            )
                                        })
                                        .collect::<Vec<_>>()
                                        .join(",")
                                };
                                format!(
                                    "{{\"sample\":{},\"value\":{:.5},\"kind\":\"blind\",\"played\":[{},{}],\"athens\":[{}],\"sparta\":[{}]}}",
                                    first_sample + i,
                                    sample.value,
                                    a,
                                    b,
                                    list(Side::Athens, athens),
                                    list(Side::Sparta, sparta)
                                )
                            }
                            Lesson::Move(_) | Lesson::Improved(_) => {
                                panic!("game {n}: a pick's sample is a move's lesson")
                            }
                        };
                    }
                    let athens = game.assignment(&combat, Side::Athens, *a).expect("Athens' picks");
                    let sparta = game.assignment(&combat, Side::Sparta, *b).expect("Sparta's picks");
                    let done = rules.resolve_combat(&combat, &athens, &sparta).expect("legal picks");
                    ([athens, sparta], done)
                }
                Err(e) => panic!("game {n}: {e:?}"),
            };
            let strikes: Vec<String> = report
                .strikes()
                .iter()
                .map(|st| {
                    format!(
                        "[{},{}]",
                        quote(&board.name(st.attacker).to_string()),
                        quote(&board.name(st.defender).to_string())
                    )
                })
                .collect();
            let hits: Vec<String> = report
                .hits()
                .iter()
                .map(|h| format!("[{},{}]", quote(&board.name(h.defender).to_string()), h.damage))
                .collect();
            let removed: Vec<String> =
                report.removed().iter().map(|&tile| quote(&board.name(tile).to_string())).collect();
            let shown: Vec<String> = Side::BOTH
                .into_iter()
                .zip(picks)
                .filter(|(_, p)| !p.picks().is_empty())
                .map(|(sd, p)| quote(&rules.show(&(sd, p)).to_string()))
                .collect();
            plies.push(format!(
                "{{\"t\":{t},\"side\":\"{mover}\",\"act\":{},\"kind\":{},\"picks\":[{}],\"mid\":{},\"strikes\":[{}],\"hits\":[{}],\"fell\":[{}],\"pos\":{},\"search\":{},\"pickSearch\":{}}}",
                quote(&rules.show(&action).to_string()),
                kind(&action),
                shown.join(","),
                quote(&mid),
                strikes.join(","),
                hits.join(","),
                removed.join(","),
                quote(&rules.show(&next).to_string()),
                search,
                pick_search,
            ));
            s = next;
        }
        assert_eq!(kept, record.samples.len(), "game {n}: a sample no decision claimed");
        let outcome = s.outcome().expect("a finished game");
        assert_eq!(s.turn(), record.turns, "game {n}: the replay ends on another turn");
        assert_eq!(outcome, record.outcome, "game {n}: the replay ends otherwise");
        let winner = outcome.winner.map_or("D", side);
        let reason = format!("{:?}", outcome.reason).to_lowercase();
        let title = format!("Game {}", n + 1);
        games.push(format!(
            "{{\"group\":\"{winner}\",\"title\":{},\"seed\":\"{}\",\"rules\":{},\"note\":\"\",\"athens\":{},\"sparta\":{},\"winner\":\"{winner}\",\"reason\":{},\"turns\":{},\"start\":{},\"plies\":[{}]}}",
            quote(&title),
            record.seed,
            // The game's ruleset, which verify_combat.py and the annotators read positions under.
            quote(&rules.to_string()),
            quote(&label),
            quote(&label),
            quote(&reason),
            s.turn(),
            quote(&start),
            plies.join(","),
        ));
        eprintln!(
            "{title}: {} turns, {winner} by {reason}; {} decisions, {} samples",
            s.turn(),
            record.decisions.len(),
            record.samples.len()
        );
        first_sample += record.samples.len();
    }
    println!("{{\"games\":[{}]}}", games.join(","));
}
