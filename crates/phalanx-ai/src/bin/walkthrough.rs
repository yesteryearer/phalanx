//! The walk-through (spec 6.9, design-achilles 2.3): every trip of a search, one at a time, as JSON for
//! the walk-through page.
//!
//! ```text
//! cargo run --release -p phalanx-ai --bin walkthrough -- [--position PPN] [--trips 12] [--seed 1] > trace.json
//! ```
//!
//! It searches from the position three ways: Achilles v0.0, under AlphaZero's untried rule; Achilles
//! under KataGo's; and Diogenes v0.1. For trip k it runs k − 1 simulations, then k, from the same seed, and
//! compares the two trees through the search's window: a run of k simulations is exactly the first k of a
//! run of k + 1 (design-achilles M4). Each trip records every step of its path, with each option as the
//! search weighed it before the trip, the position it created, and the visits and values it changed.
#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable
)]

use std::fmt::Write as _;
use std::process::ExitCode;

use phalanx_ai::{Achilles, Heuristic, Phalanx, PretendNet};
use phalanx_core::{Ruleset, Side, State};
use phalanx_search::{
    Evaluator, FirstPlay, Game, Player as Seat, Root, Search, SearchError, Settings, SplitMix64,
    Weighed,
};

/// The worked example (spec 3.9), Athens to move: the position by default.
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

/// One step of a trip: a vertex it passed through, as the search saw it before the trip.
#[derive(Clone, Debug, PartialEq)]
struct Step<S> {
    /// The vertex.
    at: usize,
    /// Its position.
    state: S,
    /// What decides there.
    decides: Root,
    /// Where one player chooses: each option as the search weighed it, and the option it would take.
    weighed: Vec<Weighed>,
    next: Option<u32>,
    /// Where both choose: each player's current mix, as the draw used it, and its average mix.
    mixes: Option<[[Vec<f64>; 2]; 2]>,
    /// The option the trip took, and whether it led to a vertex the trip created.
    taken: [u32; 2],
    new: bool,
}

/// A vertex's visits and value to the first player, before the trip and after it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Change {
    at: usize,
    visits: [u32; 2],
    value: [f32; 2],
}

/// One trip: the steps of its path; the vertex it ended at, with its position, what decides there, whether
/// the trip created it, and its priors if the search gave it any; and the visits and values it changed.
#[derive(Clone, Debug, PartialEq)]
struct Trip<S> {
    steps: Vec<Step<S>>,
    end: usize,
    end_state: S,
    end_decides: Root,
    created: bool,
    end_priors: Vec<f64>,
    backup: Vec<Change>,
}

/// The first `count` trips of a search from `root`, from `seed` (design-achilles M4).
fn trips<G: Game, E: Evaluator<G>>(
    game: &G,
    root: &G::State,
    settings: Settings,
    eval: &mut E,
    seed: u64,
    count: u32,
) -> Result<Vec<Trip<G::State>>, SearchError> {
    let mut before = Search::new(Settings { simulations: 0, ..settings });
    before.run(game, root, eval, &mut SplitMix64::new(seed))?;
    let mut out = Vec::new();
    for k in 1..=count {
        let mut after = Search::new(Settings { simulations: k, ..settings });
        after.run(game, root, eval, &mut SplitMix64::new(seed))?;
        if let Some(trip) = trip(&before, &after) {
            out.push(trip);
        }
        before = after;
    }
    Ok(out)
}

/// The trip between two searches, one simulation apart: `None` only for a search that ran none.
fn trip<G: Game>(before: &Search<G>, after: &Search<G>) -> Option<Trip<G::State>> {
    let path = after.path();
    let mut steps = Vec::new();
    for pair in path.windows(2) {
        let (at, to) = (pair[0], pair[1]);
        let vertex = before.vertex(at)?;
        let mut weighed = Vec::new();
        let next = before.weigh(at, &mut weighed);
        let mixes = matches!(vertex.decides, Root::Pair(_)).then(|| {
            Seat::BOTH.map(|seat| {
                [true, false].map(|current| {
                    let mut mix = Vec::new();
                    before.mixes(at, seat, current, &mut mix);
                    mix
                })
            })
        });
        steps.push(Step {
            at,
            state: *vertex.state,
            decides: vertex.decides,
            weighed,
            next,
            mixes,
            taken: after.vertex(to)?.option,
            new: before.vertex(to).is_none(),
        });
    }
    let end = *path.last()?;
    let backup = path
        .iter()
        .map(|&at| {
            let was = before.vertex(at).map_or((0, 0.0), |v| (v.visits, v.value));
            let now = after.vertex(at).map_or((0, 0.0), |v| (v.visits, v.value));
            Change { at, visits: [was.0, now.0], value: [was.1, now.1] }
        })
        .collect();
    let last = after.vertex(end)?;
    let mut weighed = Vec::new();
    let _ = after.weigh(end, &mut weighed);
    Some(Trip {
        steps,
        end,
        end_state: *last.state,
        end_decides: last.decides,
        created: before.vertex(end).is_none(),
        end_priors: weighed.iter().map(|w| w.prior).collect(),
        backup,
    })
}

/// What decides at a vertex, in words.
fn decides(root: Root) -> String {
    let side = |seat| if seat == Seat::First { "Athens" } else { "Sparta" };
    match root {
        Root::Over(payoff) => format!("the game is over, {payoff} to Athens"),
        Root::Move(seat) => format!("{} moves", side(seat)),
        Root::Pick(seat) => format!("{} picks targets", side(seat)),
        Root::Pair(_) => "both sides pick targets, blind".into(),
    }
}

/// A number for JSON: `null` where it is not finite.
fn number(x: f64) -> String {
    if x.is_finite() { format!("{x}") } else { "null".into() }
}

/// A string for JSON: notation and positions need only quotes and backslashes escaped.
fn text(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The names of the options at a position where one player chooses, in the search's order: actions in
/// notation, or one side's picks.
fn names(game: &Phalanx, s: &State, decides: Root) -> Vec<String> {
    let rules = game.rules();
    match decides {
        Root::Move(_) => {
            let mut actions = Vec::new();
            game.actions(s, &mut actions);
            actions.iter().map(|a| rules.show(a).to_string()).collect()
        }
        Root::Pick(seat) => {
            let side = if seat == Seat::First { Side::Athens } else { Side::Sparta };
            let mut out = Vec::new();
            let mut option = 0;
            while let Some(picks) = game.assignment(s, side, option) {
                out.push(rules.show(&(side, picks)).to_string());
                option += 1;
            }
            out
        }
        Root::Pair(_) | Root::Over(_) => Vec::new(),
    }
}

/// The option `taken` at a step, in words: an action, one side's picks, or both sides'.
fn taken(game: &Phalanx, s: &State, decides: Root, taken: [u32; 2]) -> String {
    let rules = game.rules();
    let picks = |side: Side, option: u32| {
        game.assignment(s, side, option).map_or_else(String::new, |p| {
            if p.picks().is_empty() { String::new() } else { rules.show(&(side, p)).to_string() }
        })
    };
    match decides {
        Root::Move(_) => usize::try_from(taken[0])
            .ok()
            .and_then(|i| names(game, s, decides).get(i).cloned())
            .unwrap_or_default(),
        Root::Pick(Seat::First) => picks(Side::Athens, taken[0]),
        Root::Pick(Seat::Second) => picks(Side::Sparta, taken[0]),
        Root::Pair(_) => {
            format!("{} / {}", picks(Side::Athens, taken[0]), picks(Side::Sparta, taken[1]))
        }
        Root::Over(_) => String::new(),
    }
}

/// One run's trips as a JSON object. A new position's priors are the five strongest the search gave it.
fn run_json(game: &Phalanx, name: &str, rule: &str, trips: &[Trip<State>]) -> String {
    let rules = game.rules();
    let mut out = format!("{{\"name\":{},\"rule\":{},\"trips\":[", text(name), text(rule));
    for (k, trip) in trips.iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push_str("{\"steps\":[");
        for (i, step) in trip.steps.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let labels = names(game, &step.state, step.decides);
            let _ = write!(
                out,
                "{{\"vertex\":{},\"ppn\":{},\"decides\":{},\"taken\":{},\"takenOption\":[{},{}],\"new\":{},\"next\":{},\"options\":[",
                step.at,
                text(&rules.show(&step.state).to_string()),
                text(&decides(step.decides)),
                text(&taken(game, &step.state, step.decides, step.taken)),
                step.taken[0],
                step.taken[1],
                step.new,
                step.next.map_or_else(|| "null".into(), |n| n.to_string()),
            );
            for (j, w) in step.weighed.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                let _ = write!(
                    out,
                    "{{\"name\":{},\"prior\":{},\"visits\":{},\"value\":{},\"bonus\":{},\"score\":{}}}",
                    text(labels.get(j).map_or("", String::as_str)),
                    number(w.prior),
                    w.visits,
                    w.value.map_or_else(|| "null".into(), number),
                    number(w.bonus),
                    number(w.score),
                );
            }
            out.push(']');
            if let Some(mixes) = &step.mixes {
                let list = |m: &[f64]| m.iter().map(|&x| number(x)).collect::<Vec<_>>().join(",");
                let _ = write!(
                    out,
                    ",\"mixes\":{{\"athens\":{{\"current\":[{}],\"average\":[{}]}},\"sparta\":{{\"current\":[{}],\"average\":[{}]}}}}",
                    list(&mixes[0][0]),
                    list(&mixes[0][1]),
                    list(&mixes[1][0]),
                    list(&mixes[1][1]),
                );
            }
            out.push('}');
        }
        let _ = write!(
            out,
            "],\"end\":{{\"vertex\":{},\"ppn\":{},\"decides\":{},\"created\":{},\"priors\":[",
            trip.end,
            text(&rules.show(&trip.end_state).to_string()),
            text(&decides(trip.end_decides)),
            trip.created,
        );
        let labels = names(game, &trip.end_state, trip.end_decides);
        let mut top: Vec<(&str, f64)> =
            labels.iter().map(String::as_str).zip(trip.end_priors.iter().copied()).collect();
        top.sort_by(|a, b| b.1.total_cmp(&a.1));
        top.truncate(5);
        for (j, (label, p)) in top.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{},{}]", text(label), number(*p));
        }
        out.push_str("]},\"backup\":[");
        for (j, c) in trip.backup.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"vertex\":{},\"visits\":[{},{}],\"value\":[{},{}]}}",
                c.at,
                c.visits[0],
                c.visits[1],
                number(f64::from(c.value[0])),
                number(f64::from(c.value[1])),
            );
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

/// The command line's options.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Options {
    position: String,
    trips: u32,
    seed: u64,
}

/// Parses `--name value` pairs: the worked example, 12 trips and seed 1 by default.
fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options { position: Q39.into(), trips: 12, seed: 1 };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--position" => options.position.clone_from(value),
            "--trips" => options.trips = whole(flag, value)?,
            "--seed" => options.seed = whole(flag, value)?,
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    if options.trips == 0 {
        return Err("--trips must be at least 1".into());
    }
    Ok(options)
}

/// A whole number given to `flag`.
fn whole<T: std::str::FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("{flag} takes a whole number, not {value:?}"))
}

/// The walk-through the options ask for, as one JSON document.
fn run(args: &[String]) -> Result<String, String> {
    let options = parse(args)?;
    let rules = Ruleset::default();
    let root: State = rules.parse(&options.position).map_err(|e| format!("--position: {e:?}"))?;
    let game = Phalanx::new(rules);
    let failed = |e: SearchError| format!("the search stopped: {e:?}");
    let achilles = Achilles::settings();
    let katago = Settings { first_play: FirstPlay::Reduced(0.2), ..achilles };
    let (count, seed) = (options.trips, options.seed);
    let alpha =
        trips(&game, &root, achilles, &mut PretendNet::default(), seed, count).map_err(failed)?;
    let kata =
        trips(&game, &root, katago, &mut PretendNet::default(), seed, count).map_err(failed)?;
    let diogenes = trips(&game, &root, Settings::default(), &mut Heuristic::default(), seed, count)
        .map_err(failed)?;
    let runs = [
        run_json(
            &game,
            "Achilles v0.0",
            "AlphaZero's rule: an untried option counts as an even result, 0",
            &alpha,
        ),
        run_json(
            &game,
            "Achilles v0.0, KataGo's rule",
            "KataGo's rule: an untried option counts as the position's own value, less 0.2 times the \
             square root of the priors already tried",
            &kata,
        ),
        run_json(
            &game,
            "Diogenes v0.1",
            "Diogenes' rule: every option is tried once, in order, before any is tried twice",
            &diogenes,
        ),
    ];
    Ok(format!(
        "{{\"position\":{},\"trips\":{count},\"seed\":{seed},\"runs\":[{}]}}\n",
        text(&game.rules().show(&root).to_string()),
        runs.join(",")
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(json) => {
            print!("{json}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("walkthrough: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "the toys' values are exact binary fractions")]
mod tests {
    use super::{Change, Options, Q39, decides, parse, run, trips};
    use phalanx_search::toys::{Explicit, MINIMAX};
    use phalanx_search::{Choices, Evaluator, FirstPlay, Player, Root, Settings};

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    /// G1's evaluator: a guess of 0, and weights 2, 5 and 3 at MINIMAX's root, equal weights below.
    struct Hunches;

    impl Evaluator<Explicit> for Hunches {
        fn value(&mut self, _: &Explicit, _: &u16) -> f32 {
            0.0
        }

        fn evaluate(
            &mut self,
            _: &Explicit,
            s: &u16,
            choices: Choices<'_, u16>,
            priors: &mut Vec<f64>,
        ) -> f32 {
            priors.clear();
            if *s == 0 {
                priors.extend([2.0, 5.0, 3.0]);
            } else {
                priors.resize(choices.count(), 1.0);
            }
            0.0
        }
    }

    #[test]
    fn the_trips_of_a_toy_search() {
        // G1 of design-achilles 3.1: trips 1 and 2 create B and C; trip 3 goes through B and creates spot 6
        // (0.25); trip 5 goes through B to spot 6 again, which is over, and creates nothing.
        let settings = Settings { first_play: FirstPlay::Fixed(0.0), ..Settings::default() };
        let all =
            trips(&MINIMAX, &0, settings, &mut Hunches, 1, 6).expect("the toy keeps its contract");
        assert_eq!(all.len(), 6);
        let first = &all[0];
        assert_eq!((first.steps.len(), first.end, first.end_state, first.created), (1, 1, 2, true));
        assert_eq!(first.steps[0].next, Some(1), "the strongest prior, B");
        assert_eq!((first.steps[0].taken, first.steps[0].new), ([1, 0], true));
        let third = &all[2];
        assert_eq!(third.steps.len(), 2);
        assert_eq!(
            (third.steps[0].at, third.steps[0].taken, third.steps[0].new),
            (0, [1, 0], false)
        );
        assert_eq!(third.steps[1].decides, Root::Move(Player::Second));
        assert_eq!(
            (third.steps[1].at, third.steps[1].taken, third.steps[1].new),
            (1, [0, 0], true)
        );
        assert_eq!((third.end, third.end_state, third.created), (3, 6, true));
        assert_eq!(
            third.backup,
            [
                Change { at: 0, visits: [2, 3], value: [0.0, 0.25 / 3.0] },
                Change { at: 1, visits: [1, 2], value: [0.0, 0.125] },
                Change { at: 3, visits: [0, 1], value: [0.0, 0.25] },
            ]
        );
        let fifth = &all[4];
        assert_eq!((fifth.end, fifth.end_state, fifth.created), (3, 6, false), "spot 6 again");
        let weighed = &all[1].steps[0].weighed;
        assert_eq!(weighed.len(), 3, "trip 2 weighed all three of the root's options");
        assert_eq!(weighed.iter().map(|w| w.visits).collect::<Vec<_>>(), [0, 1, 0]);
    }

    #[test]
    fn the_worked_example() {
        let json = run(&args("--trips 3")).expect("a walk-through");
        assert!(json.starts_with("{\"position\":\"A M 23 1-2 AHb3N4"), "{}", &json[..80]);
        assert_eq!(json.matches("{\"steps\":").count(), 9, "three runs of three trips");
        assert_eq!(json.matches("\"name\":\"Achilles v0.0\"").count(), 1);
        assert!(
            json.contains("\"taken\":\"g5-f5:NW\""),
            "Achilles' first trip: the strongest prior"
        );
        // Diogenes tries the root's options in order: b3's turns come first.
        assert!(json.contains("\"taken\":\"b3:NE\""), "Diogenes' first trip: the first option");
        assert!(json.ends_with("]}\n"));
        assert!(balanced(&json), "every object and array is closed, and none closes twice");
    }

    /// Whether the braces and brackets outside strings pair up, in order: a check on a JSON document's
    /// shape that needs no parser.
    fn balanced(json: &str) -> bool {
        let (mut open, mut in_string, mut escaped) = (Vec::new(), false, false);
        for c in json.chars() {
            if in_string {
                match (escaped, c) {
                    (true, _) => escaped = false,
                    (false, '\\') => escaped = true,
                    (false, '"') => in_string = false,
                    _ => {}
                }
                continue;
            }
            match c {
                '"' => in_string = true,
                '{' | '[' => open.push(c),
                '}' if open.pop() != Some('{') => return false,
                ']' if open.pop() != Some('[') => return false,
                _ => {}
            }
        }
        open.is_empty() && !in_string
    }

    #[test]
    fn a_pick_at_the_root_is_named() {
        // Only Athens chooses: e4 strikes e5 or f5. After g5-g6:SW at the worked example, only Sparta's e5
        // chooses, between e4 and d4.
        for (ppn, side) in [
            ("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1", "\"taken\":\"A: e4>"),
            (
                "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6SW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3",
                "\"taken\":\"S: e5>",
            ),
        ] {
            let line = vec!["--trips".to_string(), "2".into(), "--position".into(), ppn.into()];
            let json = run(&line).expect("a walk-through");
            assert!(json.contains(side), "{ppn}");
            assert!(json.contains("picks targets"), "{ppn}");
            assert!(balanced(&json), "{ppn}");
        }
    }

    #[test]
    fn what_decides_in_words() {
        assert_eq!(decides(Root::Move(Player::First)), "Athens moves");
        assert_eq!(decides(Root::Pick(Player::Second)), "Sparta picks targets");
        assert_eq!(decides(Root::Pair([2, 2])), "both sides pick targets, blind");
        assert_eq!(decides(Root::Over(0.5)), "the game is over, 0.5 to Athens");
        // The shape check reads escaped quotes inside strings.
        assert!(balanced("{\"a\\\"b\":[1]}"));
        assert!(!balanced("{\"a\":[1}"));
    }

    #[test]
    fn options_and_refusals() {
        assert_eq!(parse(&[]), Ok(Options { position: Q39.into(), trips: 12, seed: 1 }));
        assert_eq!(
            parse(&args("--trips 5 --seed 9 --position P")),
            Ok(Options { position: "P".into(), trips: 5, seed: 9 })
        );
        for (line, error) in [
            ("--trips", "--trips needs a value"),
            ("--trips 0", "--trips must be at least 1"),
            ("--trips many", "--trips takes a whole number, not \"many\""),
            ("--depth 3", "unknown option --depth"),
        ] {
            assert_eq!(parse(&args(line)), Err(error.to_string()), "{line}");
        }
        assert!(run(&args("--position nonsense")).unwrap_err().starts_with("--position: "));
    }
}
