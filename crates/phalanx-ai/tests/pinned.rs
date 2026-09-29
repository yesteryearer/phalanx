//! Diogenes v0.1, pinned before Achilles changes the search (design-achilles 1.1): his searches at his
//! own settings from positions of every kind, and the choices he makes there, read from commit 2b95966
//! under rules v2. Achilles' options must leave every one of them unchanged, and so must rules v3 and
//! Diogenes v0.2's filter, which v0.1 does not have (design-v3-diogenes-v0.2 D4).

use std::fmt::Write as _;

use phalanx_ai::{Diogenes, Heuristic, Phalanx, Player, Uniform};
use phalanx_core::{Phase, Ruleset, Side, State};
use phalanx_search::{Game, Node, Player as Seat, Root, Search, Settings, SplitMix64};

/// Rules v2, the rules the pins were read under.
fn v2() -> Ruleset {
    "phalanx-v2".parse().expect("rules v2's id")
}

/// The digest of every search and choice below, read from Diogenes at commit 2b95966.
const DIGEST: u64 = 0x9d3b_3f3b_35b6_3b1d;

/// The worked example (spec 3.9), Athens to move.
const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

/// FNV-1a over `text`, continuing from `hash`, as the core's digest of 1,000 games does.
fn fnv1a(hash: u64, text: &str) -> u64 {
    text.bytes().fold(hash, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Positions of every kind: the start, the worked example, its joint pick after `g5-g6:NW`, where both
/// sides choose, a combat where one side chooses, the own-order combat of design-search A2, where Sparta
/// has four options; and every seventh position of two uniform games, so that both sides are to move,
/// with each joint pick an action there led to.
fn positions(game: &Phalanx) -> Vec<State> {
    let rules = game.rules();
    let parse = |ppn: &str| rules.parse::<State>(ppn).expect("a valid position");
    let q39 = parse(Q39);
    let step = rules.parse("g5-g6:NW").expect("an action");
    let mut found = vec![
        rules.initial(),
        q39,
        game.play(&q39, step).expect("a legal action"),
        parse("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1"),
        parse("S C 8 0-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4"),
    ];
    for seed in 0..2 {
        let mut uniform = Uniform::new(rules.clone(), seed);
        let mut s = rules.initial();
        let mut ply = 0u64;
        while s.phase() == Phase::Move {
            let action = uniform.choose_action(&s).expect("an action");
            let next = game.play(&s, action).expect("a legal action");
            if ply.is_multiple_of(7) {
                found.push(s);
                if matches!(game.node(&next), Node::Joint(_)) {
                    found.push(next);
                }
            }
            s = match game.node(&next) {
                Node::Joint(_) => {
                    let picks = Side::BOTH.map(|side| uniform.choose_assignment(&next, side));
                    rules.resolve_combat(&next, &picks[0], &picks[1]).expect("valid picks").0
                }
                _ => next,
            };
            ply += 1;
        }
    }
    found
}

/// Diogenes' search from `s` at his own settings, and his choice there, in one line. Every float is
/// written as its bits.
fn pinned(game: &Phalanx, i: u64, s: &State) -> String {
    let rules = game.rules();
    let mut search = Search::new(Settings::default());
    search
        .run(game, s, &mut Heuristic::default(), &mut SplitMix64::new(i))
        .expect("Phalanx keeps its contract");
    let root = search.root();
    let options = match (root, game.node(s)) {
        (Some(Root::Move(_)), _) => {
            let mut actions = Vec::new();
            game.actions(s, &mut actions);
            u32::try_from(actions.len()).expect("a count of actions")
        }
        (_, Node::Joint([athens, sparta])) => athens * sparta,
        _ => 0,
    };
    let mut line = format!(
        "{} {:?} {} {} {:08x}",
        rules.show(s),
        root,
        search.simulations(),
        search.nodes(),
        search.value().to_bits()
    );
    for option in 0..options {
        let value = search.child_value(option).map(f32::to_bits);
        let _ = write!(line, " {}:{value:?}", search.visits(option));
    }
    let mut mix = Vec::new();
    for seat in Seat::BOTH {
        search.mix(seat, &mut mix);
        for w in &mix {
            let _ = write!(line, " {:016x}", w.to_bits());
        }
    }
    let mut diogenes = Diogenes::new(rules.clone(), 7 + i, Settings::default());
    match s.phase() {
        Phase::Move => {
            let action = diogenes.choose_action(s).expect("an action");
            let _ = write!(line, " plays {}", rules.show(&action));
        }
        Phase::Combat => {
            for side in Side::BOTH {
                let picks = diogenes.choose_assignment(s, side);
                if !picks.picks().is_empty() {
                    let _ = write!(line, " picks {}", rules.show(&(side, picks)));
                }
            }
        }
        Phase::Over(_) => {}
    }
    line
}

#[test]
fn diogenes_searches_and_chooses_as_before() {
    let game = Phalanx::new(v2());
    let found = positions(&game);
    assert!(found.len() > 20, "only {} positions", found.len());
    let lines: Vec<String> = found.iter().zip(0u64..).map(|(s, i)| pinned(&game, i, s)).collect();
    let digest = lines.iter().fold(0xcbf2_9ce4_8422_2325, |hash, line| fnv1a(hash, line));
    assert_eq!(digest, DIGEST, "the digest is {digest:#018x}:\n{}", lines.join("\n"));
}

#[test]
fn some_of_his_choices_in_plain_words() {
    // At the worked example he kills e5 with g5-f5:NW. Where only Athens chooses, e4 wounds e5, the
    // centre's holder, rather than kill f5. In the own-order combat Athens' d6 hits e7, and both of
    // Sparta's strikers focus on d6. After g5-g6:NW, Sparta's e5 hits e4. Each of these is purified to a
    // single option, so the draw does not decide it.
    let game = Phalanx::new(v2());
    let rules = game.rules();
    let found = positions(&game);
    let diogenes = |i: u64| Diogenes::new(rules.clone(), 7 + i, Settings::default());
    let played = diogenes(1).choose_action(&found[1]).expect("an action");
    assert_eq!(rules.show(&played).to_string(), "g5-f5:NW");
    let picks = |i: usize, side: Side| {
        let chosen = diogenes(u64::try_from(i).unwrap()).choose_assignment(&found[i], side);
        rules.show(&(side, chosen)).to_string()
    };
    assert_eq!(picks(3, Side::Athens), "A: e4>e5");
    assert_eq!(picks(4, Side::Athens), "A: d6>e7");
    assert_eq!(picks(4, Side::Sparta), "S: d7>d6 e7>d6");
    assert_eq!(picks(2, Side::Sparta), "S: e5>e4");
}
