//! The arena from the command line (spec 6.7, design-search 3.3):
//!
//! ```text
//! cargo run --release -p phalanx-ai --bin arena -- --x one-move --y uniform [--pairs 100] [--seed 1]
//!     [--threads 2] [--records DIR] [--position PPN]
//! ```
//!
//! The players are `uniform`, `one-move` (at section 7's temperature, 1.5), `one-move:t=<temperature>`,
//! `diogenes` (spec 6.8) and `achilles` (spec 6.9), each of the last two with optional
//! `:sims=<simulations>` and `:c=<c_init>`. `diogenes` is v0.1, and `diogenes:v=0.2` is Diogenes v0.2
//! (design-v3-diogenes-v0.2 M6). It prints X's results; with `--records` it also writes every game's
//! record to `DIR/game-0001.txt` and on.
#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable
)]

use std::path::PathBuf;
use std::process::ExitCode;

use phalanx_ai::{Achilles, Arena, Diogenes, OneMove, Player, Uniform};
use phalanx_core::{Ruleset, State};
use phalanx_search::Settings;

/// A player the command line can build.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spec {
    Uniform,
    OneMove {
        temperature: f64,
    },
    /// Diogenes v0.1, or v0.2.
    Diogenes {
        settings: Settings,
        v0_2: bool,
    },
    Achilles(Settings),
}

impl Spec {
    /// `uniform`, `one-move`, `one-move:t=<temperature>` with a finite temperature of 0 or more, or
    /// `diogenes` or `achilles`, each with optional `:sims=<n>`, at least 1, and `:c=<c_init>`, finite and
    /// 0 or more. Diogenes' may also name his version, `:v=0.1` or `:v=0.2`.
    fn parse(text: &str) -> Result<Spec, String> {
        match text {
            "uniform" => Ok(Spec::Uniform),
            "one-move" => Ok(Spec::OneMove { temperature: 1.5 }),
            _ if text == "diogenes" || text.starts_with("diogenes:") => {
                let (settings, v0_2) = Spec::search(text, "Diogenes", Settings::default(), true)?;
                Ok(Spec::Diogenes { settings, v0_2 })
            }
            _ if text == "achilles" || text.starts_with("achilles:") => {
                Spec::search(text, "Achilles", Achilles::settings(), false)
                    .map(|(settings, _)| Spec::Achilles(settings))
            }
            _ => {
                let t = text.strip_prefix("one-move:t=").ok_or_else(|| {
                    format!(
                        "unknown player {text:?}: uniform, one-move, one-move:t=<temperature>, \
                         diogenes[:v=0.2][:sims=<n>][:c=<c>] or achilles[:sims=<n>][:c=<c>]"
                    )
                })?;
                match t.parse::<f64>() {
                    Ok(temperature) if temperature.is_finite() && temperature >= 0.0 => {
                        Ok(Spec::OneMove { temperature })
                    }
                    _ => Err(format!("bad temperature {t:?}: a number of 0 or more")),
                }
            }
        }
    }

    /// A search player's settings from `<name>[:sims=<n>][:c=<c>]`, the rest as in `settings`: Diogenes'
    /// or Achilles' own. With `versions`, the name may also carry `:v=0.1` or `:v=0.2`, and the second
    /// result says whether it named v0.2.
    fn search(
        text: &str,
        name: &str,
        mut settings: Settings,
        versions: bool,
    ) -> Result<(Settings, bool), String> {
        let mut v0_2 = false;
        for part in text.split(':').skip(1) {
            let bad = || {
                let v = if versions { "v=<0.1 or 0.2>, " } else { "" };
                format!("bad {name} setting {part:?}: {v}sims=<n> or c=<c>")
            };
            match part.split_once('=').ok_or_else(bad)? {
                ("v", version) if versions => match version {
                    "0.1" => v0_2 = false,
                    "0.2" => v0_2 = true,
                    _ => return Err(format!("bad {name} version {version:?}: 0.1 or 0.2")),
                },
                ("sims", n) => match n.parse::<u32>() {
                    Ok(n) if n >= 1 => settings.simulations = n,
                    _ => return Err(format!("bad simulations {n:?}: a whole number of 1 or more")),
                },
                ("c", c) => match c.parse::<f64>() {
                    Ok(c) if c.is_finite() && c >= 0.0 => settings.c_init = c,
                    _ => return Err(format!("bad c {c:?}: a number of 0 or more")),
                },
                _ => return Err(bad()),
            }
        }
        Ok((settings, v0_2))
    }

    fn build(self, rules: &Ruleset, seed: u64) -> Box<dyn Player> {
        match self {
            Spec::Uniform => Box::new(Uniform::new(rules.clone(), seed)),
            Spec::OneMove { temperature } => {
                Box::new(OneMove::new(rules.clone(), seed, temperature))
            }
            Spec::Diogenes { settings, v0_2: false } => {
                Box::new(Diogenes::new(rules.clone(), seed, settings))
            }
            Spec::Diogenes { settings, v0_2: true } => {
                Box::new(Diogenes::v0_2(rules.clone(), seed, settings))
            }
            Spec::Achilles(settings) => Box::new(Achilles::new(rules.clone(), seed, settings)),
        }
    }
}

/// The command line's options: each player's name as given and what it builds, and the match.
#[derive(Clone, Debug, PartialEq)]
struct Options {
    x: (String, Spec),
    y: (String, Spec),
    pairs: u32,
    seed: u64,
    threads: usize,
    records: Option<PathBuf>,
    position: Option<String>,
}

/// Parses `--name value` pairs. `--x` and `--y` are required; the match defaults to 100 pairs from seed
/// 1 on two threads.
fn parse(args: &[String]) -> Result<Options, String> {
    let (mut x, mut y, mut records, mut position) = (None, None, None, None);
    let (mut pairs, mut seed, mut threads) = (100, 1, 2);
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--x" => x = Some((value.clone(), Spec::parse(value)?)),
            "--y" => y = Some((value.clone(), Spec::parse(value)?)),
            "--pairs" => pairs = number(flag, value)?,
            "--seed" => seed = number(flag, value)?,
            "--threads" => threads = number(flag, value)?,
            "--records" => records = Some(PathBuf::from(value)),
            "--position" => position = Some(value.clone()),
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    if pairs == 0 {
        return Err("--pairs must be at least 1".into());
    }
    if threads == 0 {
        return Err("--threads must be at least 1".into());
    }
    let x = x.ok_or_else(|| "--x is missing".to_string())?;
    let y = y.ok_or_else(|| "--y is missing".to_string())?;
    Ok(Options { x, y, pairs, seed, threads, records, position })
}

fn number<T: std::str::FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("{flag} takes a whole number, not {value:?}"))
}

/// `n` and the noun, singular for one.
fn count(n: impl Into<u64>, one: &str, many: &str) -> String {
    let n = n.into();
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Plays the match the options describe, writes the records if asked, and returns what to print.
fn run(args: &[String]) -> Result<String, String> {
    let options = parse(args)?;
    let rules = Ruleset::default();
    let start = match &options.position {
        Some(text) => Some(rules.parse::<State>(text).map_err(|e| format!("--position: {e:?}"))?),
        None => None,
    };
    let [(x_name, x_spec), (y_name, y_spec)] = [options.x.clone(), options.y.clone()];
    let arena = Arena {
        rules: rules.clone(),
        start,
        pairs: options.pairs,
        seed: options.seed,
        threads: options.threads,
        records: options.records.is_some(),
        names: [x_name.clone(), y_name.clone()],
    };
    let x = |seed| x_spec.build(&rules, seed);
    let y = |seed| y_spec.build(&rules, seed);
    let report = arena
        .run(&x, &y)
        .map_err(|e| format!("game {}, turn {}: {:?}", e.game + 1, e.turn, e.kind))?;
    if let Some(dir) = &options.records {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for (i, game) in report.games.iter().enumerate() {
            if let Some(record) = &game.record {
                let path = dir.join(format!("game-{:04}.txt", i + 1));
                std::fs::write(&path, record).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
    }
    let threads = u64::try_from(options.threads).unwrap_or(u64::MAX);
    Ok(format!(
        "{x_name} vs {y_name}: {}, seed {}, {}\n{}\n",
        count(options.pairs, "pair", "pairs"),
        options.seed,
        count(threads, "thread", "threads"),
        report.tally().describe(&x_name)
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("arena: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Options, Spec, parse, run};
    use phalanx_ai::Achilles;
    use phalanx_core::{Ruleset, Side, State};
    use phalanx_search::Settings;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn players() {
        assert_eq!(Spec::parse("uniform"), Ok(Spec::Uniform));
        assert_eq!(Spec::parse("one-move"), Ok(Spec::OneMove { temperature: 1.5 }));
        assert_eq!(Spec::parse("one-move:t=0.5"), Ok(Spec::OneMove { temperature: 0.5 }));
        assert_eq!(Spec::parse("one-move:t=0"), Ok(Spec::OneMove { temperature: 0.0 }));
        for bad in [
            "random",
            "one-move:t=",
            "one-move:t=hot",
            "one-move:t=-1",
            "one-move:t=inf",
            "one-move:t=NaN",
        ] {
            assert!(Spec::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn diogenes_and_its_settings() {
        let with = |simulations, c_init| Spec::Diogenes {
            settings: Settings { simulations, c_init, ..Settings::default() },
            v0_2: false,
        };
        let v0_1 = Spec::Diogenes { settings: Settings::default(), v0_2: false };
        assert_eq!(Spec::parse("diogenes"), Ok(v0_1));
        assert_eq!(Spec::parse("diogenes:sims=500"), Ok(with(500, 1.25)));
        assert_eq!(Spec::parse("diogenes:sims=500:c=0.5"), Ok(with(500, 0.5)));
        assert_eq!(Spec::parse("diogenes:c=3:sims=1000"), Ok(with(1000, 3.0)));
        for (bad, error) in [
            ("diogenes:", "bad Diogenes setting \"\": v=<0.1 or 0.2>, sims=<n> or c=<c>"),
            ("diogenes:sims", "bad Diogenes setting \"sims\": v=<0.1 or 0.2>, sims=<n> or c=<c>"),
            (
                "diogenes:depth=3",
                "bad Diogenes setting \"depth=3\": v=<0.1 or 0.2>, sims=<n> or c=<c>",
            ),
            ("diogenes:sims=0", "bad simulations \"0\": a whole number of 1 or more"),
            ("diogenes:sims=many", "bad simulations \"many\": a whole number of 1 or more"),
            ("diogenes:c=-1", "bad c \"-1\": a number of 0 or more"),
            ("diogenes:c=inf", "bad c \"inf\": a number of 0 or more"),
        ] {
            assert_eq!(Spec::parse(bad), Err(error.to_string()), "{bad}");
        }
        assert!(Spec::parse("diogenesx").is_err(), "not a Diogenes spec");
    }

    /// Diogenes v0.2 is `diogenes:v=0.2`, with the same settings as v0.1; `diogenes` stays v0.1
    /// (design-v3-diogenes-v0.2 M6).
    #[test]
    fn diogenes_versions() {
        let v0_2 = |simulations, c_init| Spec::Diogenes {
            settings: Settings { simulations, c_init, ..Settings::default() },
            v0_2: true,
        };
        let v0_1 = Spec::Diogenes { settings: Settings::default(), v0_2: false };
        assert_eq!(Spec::parse("diogenes:v=0.1"), Ok(v0_1));
        assert_eq!(Spec::parse("diogenes:v=0.2"), Ok(v0_2(3_000, 1.25)));
        assert_eq!(Spec::parse("diogenes:v=0.2:sims=500:c=0.5"), Ok(v0_2(500, 0.5)));
        assert_eq!(Spec::parse("diogenes:sims=500:v=0.2"), Ok(v0_2(500, 1.25)));
        for (bad, error) in [
            ("diogenes:v=0.3", "bad Diogenes version \"0.3\": 0.1 or 0.2"),
            ("diogenes:v=", "bad Diogenes version \"\": 0.1 or 0.2"),
            ("achilles:v=0.2", "bad Achilles setting \"v=0.2\": sims=<n> or c=<c>"),
        ] {
            assert_eq!(Spec::parse(bad), Err(error.to_string()), "{bad}");
        }
    }

    #[test]
    fn each_version_of_diogenes_is_built_as_named() {
        // Athens' c3 and d3 deal damage only both on d4 (tests/diogenes.rs). After one simulation v0.1
        // draws any of the four assignments, and v0.2 plays that one at every seed.
        let rules = Ruleset::default();
        let s: State = rules
            .parse("A C 5 0-0 AHb2N4 AHc2N4 AHd2N4 AHc3N4 AHd3N4 SHc4S4 SHd4S4 SHe4S4")
            .unwrap();
        let played = |v0_2| {
            let settings = Settings { simulations: 1, ..Settings::default() };
            (1..=8)
                .map(|seed| {
                    let picks = Spec::Diogenes { settings, v0_2 }
                        .build(&rules, seed)
                        .choose_assignment(&s, Side::Athens);
                    rules.show(&(Side::Athens, picks)).to_string()
                })
                .collect::<BTreeSet<String>>()
        };
        assert_eq!(played(true).into_iter().collect::<Vec<_>>(), ["A: c3>d4 d3>d4"]);
        assert!(played(false).len() > 1, "v0.1 drew {:?}", played(false));
    }

    #[test]
    fn a_match_of_diogenes_versions_is_recorded_under_their_names() {
        let dir = std::env::temp_dir().join(format!("phalanx-arena-v0-2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut line = args(&format!(
            "--x diogenes:v=0.2:sims=8 --y diogenes:sims=8 --pairs 1 --threads 1 --records {}",
            dir.display()
        ));
        // Two turns from the round limit: two decisions a side.
        line.extend(["--position".into(), "A M 119 0-0 AHe4N4 AHd5N4 SHe6S4 SHf6S4".into()]);
        let text = run(&line).unwrap();
        assert!(
            text.starts_with(
                "diogenes:v=0.2:sims=8 vs diogenes:sims=8: 1 pair, seed 1, 1 thread\n"
            ),
            "{text}"
        );
        let first = std::fs::read_to_string(dir.join("game-0001.txt")).unwrap();
        assert!(first.contains("[Athens \"diogenes:v=0.2:sims=8 seed "), "{first}");
        assert!(first.contains("[Sparta \"diogenes:sims=8 seed "), "{first}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn achilles_and_his_settings() {
        let with = |simulations, c_init| {
            Spec::Achilles(Settings { simulations, c_init, ..Achilles::settings() })
        };
        assert_eq!(Spec::parse("achilles"), Ok(Spec::Achilles(Achilles::settings())));
        assert_eq!(Spec::parse("achilles:sims=500"), Ok(with(500, 1.25)));
        assert_eq!(Spec::parse("achilles:c=3:sims=1000"), Ok(with(1000, 3.0)));
        for (bad, error) in [
            ("achilles:", "bad Achilles setting \"\": sims=<n> or c=<c>"),
            ("achilles:depth=3", "bad Achilles setting \"depth=3\": sims=<n> or c=<c>"),
            ("achilles:sims=0", "bad simulations \"0\": a whole number of 1 or more"),
            ("achilles:c=-1", "bad c \"-1\": a number of 0 or more"),
        ] {
            assert_eq!(Spec::parse(bad), Err(error.to_string()), "{bad}");
        }
        assert!(Spec::parse("achillesx").is_err(), "not an Achilles spec");
    }

    #[test]
    fn options_and_their_defaults() {
        assert_eq!(
            parse(&args(
                "--x one-move:t=0 --y uniform --pairs 3 --seed 9 --threads 1 --records out --position P"
            )),
            Ok(Options {
                x: ("one-move:t=0".into(), Spec::OneMove { temperature: 0.0 }),
                y: ("uniform".into(), Spec::Uniform),
                pairs: 3,
                seed: 9,
                threads: 1,
                records: Some("out".into()),
                position: Some("P".into()),
            })
        );
        let defaults = parse(&args("--y uniform --x one-move")).unwrap();
        assert_eq!((defaults.pairs, defaults.seed, defaults.threads), (100, 1, 2));
        assert_eq!((defaults.records, defaults.position), (None, None));
    }

    #[test]
    fn refusals() {
        for (line, error) in [
            ("--x uniform", "--y is missing"),
            ("--y uniform", "--x is missing"),
            ("--x uniform --y", "--y needs a value"),
            ("--x uniform --y uniform --pairs 0", "--pairs must be at least 1"),
            ("--x uniform --y uniform --threads 0", "--threads must be at least 1"),
            ("--x uniform --y uniform --pairs many", "--pairs takes a whole number, not \"many\""),
            ("--x uniform --y uniform --colour red", "unknown option --colour"),
            (
                "--x random --y uniform",
                "unknown player \"random\": uniform, one-move, one-move:t=<temperature>, \
                 diogenes[:v=0.2][:sims=<n>][:c=<c>] or achilles[:sims=<n>][:c=<c>]",
            ),
        ] {
            assert_eq!(parse(&args(line)), Err(error.to_string()), "{line}");
        }
    }

    #[test]
    fn a_bad_position_is_refused_before_any_game() {
        let error = run(&args("--x uniform --y uniform --position nonsense")).unwrap_err();
        assert!(error.starts_with("--position: "), "{error}");
    }

    #[test]
    fn records_are_written_one_file_a_game() {
        let dir =
            std::env::temp_dir().join(format!("phalanx-arena-records-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let line =
            format!("--x uniform --y uniform --pairs 1 --threads 1 --records {}", dir.display());
        run(&args(&line)).unwrap();
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["game-0001.txt", "game-0002.txt"]);
        let first = std::fs::read_to_string(dir.join("game-0001.txt")).unwrap();
        let header =
            "[Game \"Phalanx\"]\n[Ruleset \"phalanx-v4\"]\n[Date \"\"]\n[Athens \"uniform seed ";
        assert!(first.starts_with(header), "{first}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_match_prints_its_header_and_tally() {
        let text = run(&args("--x uniform --y uniform --pairs 1 --threads 1")).unwrap();
        assert!(
            text.starts_with("uniform vs uniform: 1 pair, seed 1, 1 thread\nuniform  "),
            "{text}"
        );
        assert!(text.contains("\n  as Athens ") && text.ends_with(" turns\n"), "{text}");
    }
}
