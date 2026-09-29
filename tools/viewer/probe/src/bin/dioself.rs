//! Scratch: Diogenes against himself at one budget, several games at once from the real start. Game n's
//! seeds are the first two numbers of a generator seeded with 1 + n, Athens' then Sparta's, as the arena
//! seeds its pairs. Each game is written as the replay page's data the moment it ends, and every decision
//! is logged with its time.
//!
//! Usage: dioself <simulations> <games> <out dir> [round limit, in rounds: 60 by default] [version: 0.1 or
//! 0.2, 0.1 by default] [support: same, rules v3's and the default, or front, rules v2's]
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Instant;

use phalanx_ai::{Diogenes, Player};
use phalanx_core::{Action, Assignment, AssignmentError, Params, Ruleset, Side, SupportRule};
use phalanx_search::{Settings, SplitMix64};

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

fn play(n: usize, simulations: u32, rules: &Ruleset, v0_2: bool, out: &PathBuf) -> String {
    let rules = rules.clone();
    let mut g = SplitMix64::new(1 + u64::try_from(n).expect("a small number"));
    let seeds = [g.next_u64(), g.next_u64()];
    let settings = Settings { simulations, ..Settings::default() };
    let build = |seed| {
        if v0_2 {
            Diogenes::v0_2(rules.clone(), seed, settings)
        } else {
            Diogenes::new(rules.clone(), seed, settings)
        }
    };
    let mut players = [build(seeds[0]), build(seeds[1])];
    let board = rules.board();
    let mut s = rules.initial();
    let start = rules.show(&s).to_string();
    let mut plies = Vec::new();
    let began = Instant::now();
    while s.outcome().is_none() {
        let mover = s.to_act();
        let t = s.turn();
        let clock = Instant::now();
        let action = players[usize::from(mover == Side::Sparta)].choose_action(&s).expect("an action");
        let moved = clock.elapsed().as_secs_f64();
        let combat = rules.apply_action(&s, action).expect("a legal action");
        let mid = rules.show(&combat).to_string();
        let none = Assignment::new();
        let clock = Instant::now();
        let (picks, (next, report)) = match rules.resolve_combat(&combat, &none, &none) {
            Ok(done) => ([Assignment::new(), Assignment::new()], done),
            Err(AssignmentError::Missing { .. }) => {
                let athens = players[0].choose_assignment(&combat, Side::Athens);
                let sparta = players[1].choose_assignment(&combat, Side::Sparta);
                let done = rules.resolve_combat(&combat, &athens, &sparta).expect("legal picks");
                ([athens, sparta], done)
            }
            Err(e) => panic!("game {n}: {e:?}"),
        };
        let picked = clock.elapsed().as_secs_f64();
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
            .zip(picks)
            .filter(|(_, p)| !p.picks().is_empty())
            .map(|(sd, p)| quote(&rules.show(&(sd, p)).to_string()))
            .collect();
        eprintln!(
            "game {} turn {t}: {} {} in {moved:.1} s{}",
            n + 1,
            side(mover),
            rules.show(&action),
            if shown.is_empty() { String::new() } else { format!(", picks {} in {picked:.1} s", shown.join(" ")) }
        );
        plies.push(format!(
            "{{\"t\":{t},\"side\":\"{}\",\"act\":{},\"kind\":{},\"picks\":[{}],\"mid\":{},\"strikes\":[{}],\"hits\":[{}],\"fell\":[{}],\"pos\":{},\"seconds\":{:.1}}}",
            side(mover),
            quote(&rules.show(&action).to_string()),
            kind(&action),
            shown.join(","),
            quote(&mid),
            strikes.join(","),
            hits.join(","),
            removed.join(","),
            quote(&rules.show(&next).to_string()),
            moved + picked,
        ));
        s = next;
    }
    let outcome = s.outcome().expect("a finished game");
    let winner = outcome.winner.map_or("D", side);
    let reason = format!("{:?}", outcome.reason).to_lowercase();
    let minutes = began.elapsed().as_secs_f64() / 60.0;
    let game = format!(
        "{{\"title\":\"Game {}\",\"rules\":{},\"version\":\"{}\",\"roundLimit\":{},\"seeds\":[\"{}\",\"{}\"],\"simulations\":{simulations},\"winner\":\"{winner}\",\"reason\":{},\"turns\":{},\"minutes\":{minutes:.1},\"start\":{},\"plies\":[{}]}}",
        n + 1,
        quote(&rules.to_string()),
        if v0_2 { "0.2" } else { "0.1" },
        rules.params().round_limit,
        seeds[0],
        seeds[1],
        quote(&reason),
        s.turn(),
        quote(&start),
        plies.join(","),
    );
    fs::write(out.join(format!("game-{}.json", n + 1)), &game).expect("the game's file");
    eprintln!("game {} over: {winner} by {reason} at turn {} after {minutes:.1} min", n + 1, s.turn());
    game
}

fn main() {
    let mut args = std::env::args().skip(1);
    let simulations: u32 = args.next().and_then(|a| a.parse().ok()).expect("simulations");
    let games: usize = args.next().and_then(|a| a.parse().ok()).expect("games");
    let out = PathBuf::from(args.next().expect("an out dir"));
    let round_limit: u8 = args.next().map_or(60, |a| a.parse().expect("a round limit in rounds"));
    let v0_2 = match args.next().as_deref() {
        None | Some("0.1") => false,
        Some("0.2") => true,
        Some(other) => panic!("version {other:?}: 0.1 or 0.2"),
    };
    let support = match args.next().as_deref() {
        None | Some("same") => SupportRule::Same,
        Some("front") => SupportRule::Front,
        Some(other) => panic!("support {other:?}: same or front"),
    };
    let rules = Ruleset::new(Params { round_limit, support, ..Params::default() }).expect("a valid round limit: 1 to 200 rounds");
    let version = if v0_2 { "0.2" } else { "0.1" };
    eprintln!("rules {rules}: {} turns at most; Diogenes v{version}", 2 * u16::from(round_limit));
    fs::create_dir_all(&out).expect("the out dir");
    let handles: Vec<_> = (0..games)
        .map(|n| {
            let (out, rules) = (out.clone(), rules.clone());
            thread::spawn(move || play(n, simulations, &rules, v0_2, &out))
        })
        .collect();
    let results: Vec<String> = handles.into_iter().map(|h| h.join().expect("a game")).collect();
    fs::write(out.join("games.json"), format!("{{\"games\":[{}]}}", results.join(","))).expect("the games file");
    eprintln!("all {games} games done");
}
