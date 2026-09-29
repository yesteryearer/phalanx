//! Scratch: a dioself run's log turned into its games.json, for a page of games still being played. Each
//! game is replayed from its log lines, the engine giving every position, strike, hit and fall as dioself
//! records them; a game without an ending line has the winner "?".
//!
//! Usage: logtogames <log> <games> <rules id> <simulations> <version> > games.json
use std::fmt::Write as _;

use phalanx_core::{Action, Assignment, Pick, Ruleset, Side, State};
use phalanx_search::SplitMix64;

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let log = std::fs::read_to_string(&args[1]).expect("a log");
    let games: usize = args[2].parse().expect("games");
    let rules: Ruleset = args[3].parse().expect("a ruleset id");
    let simulations: u32 = args[4].parse().expect("simulations");
    let version = &args[5];
    let board = rules.board();
    let mut out = Vec::new();
    for n in 1..=games {
        // dioself seeds its game n, counted from 0, with 1 + n: game 1 here is its n = 0.
        let mut g = SplitMix64::new(n as u64);
        let seeds = [g.next_u64(), g.next_u64()];
        let mut s: State = rules.initial();
        let start = rules.show(&s).to_string();
        let prefix = format!("game {n} turn ");
        let mut plies = Vec::new();
        let (mut minutes, mut last) = (0.0, 0);
        for line in log.lines().filter(|l| l.starts_with(&prefix)) {
            let rest = &line[prefix.len()..];
            let (turn, rest) = rest.split_once(": ").expect("turn");
            let t: u16 = turn.parse().expect("a turn");
            let mut words = rest.split_whitespace();
            let side = words.next().expect("a side").to_string();
            let act_text = words.next().expect("an action");
            let act: Action = rules.parse(act_text).expect("an action");
            let seconds: f64 = rest
                .split(" in ")
                .skip(1)
                .map(|x| x.split(" s").next().expect("seconds").parse::<f64>().expect("a number"))
                .sum();
            let combat = rules.apply_action(&s, act).expect("a legal action");
            let mut picks = [Assignment::new(), Assignment::new()];
            for quoted in rest.split('"').skip(1).step_by(2) {
                let (who, list) = quoted.split_once(": ").expect("side: picks");
                let i = usize::from(who == "S");
                for pair in list.split_whitespace() {
                    let (a, b) = pair.split_once('>').expect("striker>target");
                    let pick = Pick { striker: board.parse_tile(a).expect("tile"), target: board.parse_tile(b).expect("tile") };
                    assert!(picks[i].insert(pick));
                }
            }
            let (next, report) = rules.resolve_combat(&combat, &picks[0], &picks[1]).expect("picks that fit");
            let name = |t| quote(&board.name(t).to_string());
            let strikes: Vec<String> = report.strikes().iter().map(|x| format!("[{},{}]", name(x.attacker), name(x.defender))).collect();
            let hits: Vec<String> = report.hits().iter().map(|h| format!("[{},{}]", name(h.defender), h.damage)).collect();
            let fell: Vec<String> = report.removed().iter().map(|&t| name(t)).collect();
            let shown: Vec<String> = Side::BOTH
                .into_iter()
                .zip(picks)
                .filter(|(_, p)| !p.picks().is_empty())
                .map(|(sd, p)| quote(&rules.show(&(sd, p)).to_string()))
                .collect();
            let kind = match act {
                Action::Turn { .. } => 0,
                Action::Step { .. } => 1,
                Action::Stride { .. } => 2,
            };
            plies.push(format!(
                "{{\"t\":{t},\"side\":\"{side}\",\"act\":{},\"kind\":{kind},\"picks\":[{}],\"mid\":{},\"strikes\":[{}],\"hits\":[{}],\"fell\":[{}],\"pos\":{},\"seconds\":{seconds:.1}}}",
                quote(act_text),
                shown.join(","),
                quote(&rules.show(&combat).to_string()),
                strikes.join(","),
                hits.join(","),
                fell.join(","),
                quote(&rules.show(&next).to_string()),
            ));
            minutes += seconds / 60.0;
            last = t;
            s = next;
        }
        let (winner, reason) = match s.outcome() {
            Some(o) => (o.winner.map_or("D", |w| if w == Side::Athens { "A" } else { "S" }).to_string(), format!("{:?}", o.reason).to_lowercase()),
            None => ("?".to_string(), "in progress".to_string()),
        };
        let mut game = String::new();
        let _ = write!(
            game,
            "{{\"title\":\"Game {n}\",\"rules\":{},\"version\":\"{version}\",\"roundLimit\":{},\"seeds\":[\"{}\",\"{}\"],\"simulations\":{simulations},\"winner\":\"{winner}\",\"reason\":{},\"turns\":{last},\"minutes\":{minutes:.1},\"start\":{},\"plies\":[{}]}}",
            quote(&rules.to_string()),
            rules.params().round_limit,
            seeds[0],
            seeds[1],
            quote(&reason),
            quote(&start),
            plies.join(","),
        );
        out.push(game);
    }
    println!("{{\"games\":[{}]}}", out.join(","));
}
