//! Game records (design-achilles-v0.1 M4, M6): the binary format byte by byte, round trips, every way bytes
//! can fail to be a record, and the replay that follows each piece from move to move.

use phalanx_core::{Action, Outcome, Params, Reason, Ruleset, Side};
use phalanx_learn::record::{
    Decision, GameRecord, Lesson, MAGIC, READABLE, RecordError, Sample, Sharpness, VERSION,
    entropy, read_file, read_games, read_header, write_game, write_header,
};

fn rules() -> Ruleset {
    Ruleset::default()
}

fn action(text: &str) -> Action {
    rules().parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// A draw at the round limit with nothing in it.
fn empty() -> GameRecord {
    GameRecord {
        seed: 1,
        decisions: Vec::new(),
        samples: Vec::new(),
        outcome: Outcome { winner: None, reason: Reason::RoundLimit },
        turns: 120,
        would_resign: None,
    }
}

/// A record with every kind of decision and lesson.
fn full() -> GameRecord {
    GameRecord {
        seed: 0xdead_beef_0123_4567,
        decisions: vec![
            Decision::Action(action("c2-c3:N")),
            Decision::Picks([1, 0]),
            Decision::Action(action("g8-g7:S")),
            Decision::Picks([0, 3]),
        ],
        samples: vec![
            Sample {
                ply: 0,
                value: 0.25,
                lesson: Lesson::Move(vec![(action("c2-c3:N"), 700), (action("a1:NE"), 100)]),
            },
            Sample {
                ply: 1,
                value: -0.5,
                lesson: Lesson::Pick { side: Side::Sparta, visits: vec![3, 797] },
            },
            Sample {
                ply: 3,
                value: 0.125,
                lesson: Lesson::Blind([vec![0.5, 0.5], vec![0.25, 0.25, 0.125, 0.375]]),
            },
            Sample {
                ply: 2,
                value: 0.75,
                lesson: Lesson::Improved(vec![
                    (action("g8-g7:S"), 9, 0.875),
                    (action("i9:SW"), 1, 0.125),
                ]),
            },
            Sample {
                ply: 3,
                value: -0.125,
                lesson: Lesson::PickImproved {
                    side: Side::Athens,
                    visits: vec![6, 2],
                    target: vec![0.625, 0.375],
                },
            },
        ],
        outcome: Outcome { winner: Some(Side::Sparta), reason: Reason::Resignation },
        turns: 57,
        would_resign: Some((2, Side::Athens)),
    }
}

#[test]
fn the_header_and_an_empty_game_byte_by_byte() {
    let mut bytes = Vec::new();
    write_header(&rules(), &mut bytes);
    assert_eq!(&bytes[..4], b"PHXG");
    assert_eq!(bytes[4..6], [2, 0], "version 2");
    assert_eq!(bytes[6..8], [10, 0], "an id of ten bytes");
    assert_eq!(&bytes[8..], b"phalanx-v4");
    let mut game = Vec::new();
    write_game(&empty(), &mut game);
    let body: Vec<u8> = [
        &[1, 0, 0, 0, 0, 0, 0, 0][..], // the seed
        &[0, 2],                       // a draw, at the round limit
        &[120, 0],                     // on turn 120
        &[0],                          // no resignation
        &[0, 0, 0, 0],                 // no decisions
        &[0, 0, 0, 0],                 // no samples
    ]
    .concat();
    assert_eq!(game[..4], [21, 0, 0, 0], "the body's length");
    assert_eq!(game[4..], body[..]);
    assert_eq!((MAGIC, VERSION, READABLE), (*b"PHXG", 2, [1, 2]));
}

#[test]
fn version_1_files_still_read() {
    // A version-1 file is a version-2 file with the old version number and none of the new lessons.
    let mut bytes = Vec::new();
    write_header(&rules(), &mut bytes);
    bytes[4..6].copy_from_slice(&1u16.to_le_bytes());
    let old = GameRecord { samples: full().samples[..3].to_vec(), ..full() };
    write_game(&old, &mut bytes);
    let (read_rules, games) = read_file(&bytes).expect("a version-1 file");
    assert_eq!((read_rules, games), (rules(), vec![old]));
    assert_eq!(read_header(&bytes).map(|(_, start)| start), Ok(18));
}

#[test]
fn the_gumbel_lessons_byte_by_byte() {
    // Before decision 0, worth ½: one action, 828, visited 7 times, at ¾ under the improved policy;
    // before decision 1, worth −1: Athens picks among two, visited 1 and 2, at ¼ and ¾.
    let record = GameRecord {
        decisions: vec![Decision::Action(action("c2-c3:N")), Decision::Picks([0, 0])],
        samples: vec![
            Sample {
                ply: 0,
                value: 0.5,
                lesson: Lesson::Improved(vec![(action("c2-c3:N"), 7, 0.75)]),
            },
            Sample {
                ply: 1,
                value: -1.0,
                lesson: Lesson::PickImproved {
                    side: Side::Athens,
                    visits: vec![1, 2],
                    target: vec![0.25, 0.75],
                },
            },
        ],
        ..empty()
    };
    let mut bytes = Vec::new();
    write_game(&record, &mut bytes);
    let body: Vec<u8> = [
        &[1, 0, 0, 0, 0, 0, 0, 0][..],
        &[0, 2, 120, 0],
        &[0],
        &[2, 0, 0, 0],
        &[0, 60, 3],
        &[1, 0, 0, 0, 0, 0, 0, 0, 0],
        &[2, 0, 0, 0],
        &[0, 0, 0, 0, 0, 0, 0, 0x3f, 3, 1, 0], // worth ½, tag 3, one action
        &[60, 3, 7, 0, 0, 0, 0, 0, 0x40, 0x3f], // 828, 7 visits, ¾
        &[1, 0, 0, 0, 0, 0, 0x80, 0xbf, 4, 0, 2, 0], // worth −1, tag 4, Athens, two options
        &[1, 0, 0, 0, 2, 0, 0, 0],             // the visits
        &[0, 0, 0x80, 0x3e, 0, 0, 0x40, 0x3f], // ¼ and ¾
    ]
    .concat();
    assert_eq!(bytes[..4], u32::try_from(body.len()).unwrap().to_le_bytes());
    assert_eq!(bytes[4..], body[..]);
    assert!(record.samples[0].lesson.is_move() && !record.samples[1].lesson.is_move());
}

#[test]
fn decisions_and_lessons_byte_by_byte() {
    // c2-c3:N is c2's step up-left, facing N: tile 7, slot 5, so 7 × 114 + 30 = 828.
    assert_eq!(action("c2-c3:N").index(), 828);
    let record = GameRecord {
        decisions: vec![Decision::Action(action("c2-c3:N")), Decision::Picks([2, 1])],
        samples: vec![
            Sample { ply: 0, value: 0.5, lesson: Lesson::Move(vec![(action("c2-c3:N"), 7)]) },
            Sample {
                ply: 1,
                value: -1.0,
                lesson: Lesson::Pick { side: Side::Athens, visits: vec![1, 2, 3, 4] },
            },
            Sample { ply: 1, value: 0.0, lesson: Lesson::Blind([vec![1.0], vec![0.5, 0.5]]) },
        ],
        would_resign: Some((1, Side::Sparta)),
        ..empty()
    };
    let mut bytes = Vec::new();
    write_game(&record, &mut bytes);
    let half = 0.5f64.to_le_bytes();
    let body: Vec<u8> = [
        &[1, 0, 0, 0, 0, 0, 0, 0][..],
        &[0, 2, 120, 0],
        &[2, 1, 0, 0, 0],             // Sparta would have resigned at decision 1
        &[2, 0, 0, 0],                // two decisions:
        &[0, 60, 3],                  // the action 828 = 3 × 256 + 60
        &[1, 2, 0, 0, 0, 1, 0, 0, 0], // Athens' option 2 and Sparta's 1
        &[3, 0, 0, 0],                // three samples:
        &[0, 0, 0, 0, 0, 0, 0, 0x3f, 0, 1, 0], // before decision 0, worth ½, a move of one action
        &[60, 3, 7, 0, 0, 0],         // 828, visited 7 times
        &[1, 0, 0, 0, 0, 0, 0x80, 0xbf, 1, 0, 4, 0], // before decision 1, worth −1, Athens picks among 4
        &[1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0],
        &[1, 0, 0, 0, 0, 0, 0, 0, 2], // worth 0, both pick
        &[1, 0],
        &1.0f64.to_le_bytes(),
        &[2, 0],
        &half,
        &half,
    ]
    .concat();
    assert_eq!(bytes[..4], u32::try_from(body.len()).unwrap().to_le_bytes());
    assert_eq!(bytes[4..], body[..]);
}

#[test]
fn records_round_trip() {
    let mut bytes = Vec::new();
    write_header(&rules(), &mut bytes);
    for record in [empty(), full(), full()] {
        write_game(&record, &mut bytes);
    }
    let (read_rules, games) = read_file(&bytes).expect("a whole file");
    assert_eq!(read_rules, rules());
    assert_eq!(games, [empty(), full(), full()]);
    let (_, start) = read_header(&bytes).expect("a header");
    assert_eq!(start, 18);
    assert_eq!(read_games(&rules(), &bytes[start..]), (vec![empty(), full(), full()], None));
    // Another ruleset's id round-trips too.
    let small =
        Ruleset::new(Params { radius: 2, pieces_per_side: 3, start_row: 2, ..Params::default() })
            .expect("a valid ruleset");
    let mut other = Vec::new();
    write_header(&small, &mut other);
    assert_eq!(read_header(&other).map(|(r, _)| r), Ok(small));
}

#[test]
fn a_cut_file_keeps_its_whole_games() {
    let mut bytes = Vec::new();
    write_header(&rules(), &mut bytes);
    let (_, start) = read_header(&bytes).expect("a header");
    write_game(&full(), &mut bytes);
    let whole = bytes.len();
    write_game(&full(), &mut bytes);
    // Cut anywhere inside the second game: the first survives, and the reading says it was cut.
    for end in whole + 1..bytes.len() {
        let (games, error) = read_games(&rules(), &bytes[start..end]);
        assert_eq!(games, [full()], "cut at {end}");
        assert_eq!(error, Some(RecordError::Truncated), "cut at {end}");
        assert_eq!(read_file(&bytes[..end]), Err(RecordError::Truncated));
    }
    assert_eq!(read_games(&rules(), &bytes[start..whole]), (vec![full()], None));
    // Cut inside the header.
    for end in 0..start {
        assert!(read_header(&bytes[..end]).is_err(), "cut at {end}");
    }
}

#[test]
fn bytes_that_are_not_records() {
    let mut bytes = Vec::new();
    write_header(&rules(), &mut bytes);
    let mut bad = bytes.clone();
    bad[0] = b'X';
    assert_eq!(read_header(&bad), Err(RecordError::Magic));
    let mut bad = bytes.clone();
    bad[4] = 3;
    assert_eq!(read_header(&bad), Err(RecordError::Version(3)));
    let mut bad = bytes.clone();
    bad[4] = 0;
    assert_eq!(read_header(&bad), Err(RecordError::Version(0)));
    let mut bad = bytes.clone();
    bad[8] = b'Q';
    assert_eq!(read_header(&bad), Err(RecordError::Rules));
    // A game whose fields hold what no record writes.
    let mut game = Vec::new();
    write_game(&full(), &mut game);
    for (at, value, error) in [
        (4 + 8, 3, RecordError::Malformed("side")),
        (4 + 9, 5, RecordError::Malformed("reason")),
        (4 + 12, 3, RecordError::Malformed("side")),
        (4 + 21, 2, RecordError::Malformed("decision")),
    ] {
        let mut bad = game.clone();
        bad[at] = value;
        assert_eq!(read_games(&rules(), &bad).1, Some(error), "byte {at} set to {value}");
    }
    // An action index past the board's 6,954 slots.
    let mut bad = game.clone();
    bad[4 + 22..4 + 24].copy_from_slice(&7_000u16.to_le_bytes());
    assert_eq!(read_games(&rules(), &bad).1, Some(RecordError::Malformed("action")));
    // A body longer than its fields.
    let mut bad = game.clone();
    let length = u32::from_le_bytes(bad[..4].try_into().unwrap()) + 1;
    bad[..4].copy_from_slice(&length.to_le_bytes());
    bad.push(0);
    assert_eq!(read_games(&rules(), &bad).1, Some(RecordError::Malformed("length")));
    // A count far past the bytes left is cut short, not trusted.
    let mut bad = Vec::new();
    write_game(&empty(), &mut bad);
    bad[4 + 13..4 + 17].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(read_games(&rules(), &bad).1, Some(RecordError::Truncated));
    assert_eq!(
        RecordError::Version(3).to_string(),
        "game file version 3, but only 1 and 2 are read"
    );
    // In the Gumbel lessons' record of `the_gumbel_lessons_byte_by_byte`, the first sample's tag lies at
    // body offset 41 and the second's side at 63: a tag no record writes, and a side that is not one.
    let gumbel = GameRecord {
        decisions: vec![Decision::Action(action("c2-c3:N")), Decision::Picks([0, 0])],
        samples: vec![
            Sample {
                ply: 0,
                value: 0.5,
                lesson: Lesson::Improved(vec![(action("c2-c3:N"), 7, 0.75)]),
            },
            Sample {
                ply: 1,
                value: -1.0,
                lesson: Lesson::PickImproved {
                    side: Side::Athens,
                    visits: vec![1, 2],
                    target: vec![0.25, 0.75],
                },
            },
        ],
        ..empty()
    };
    let mut game = Vec::new();
    write_game(&gumbel, &mut game);
    assert_eq!((game[4 + 41], game[4 + 62], game[4 + 63]), (3, 4, 0));
    let mut bad = game.clone();
    bad[4 + 41] = 5;
    assert_eq!(read_games(&rules(), &bad).1, Some(RecordError::Malformed("lesson")));
    let mut bad = game.clone();
    bad[4 + 63] = 2;
    assert_eq!(read_games(&rules(), &bad).1, Some(RecordError::Malformed("side")));
    // A Gumbel pick cut inside its probabilities is truncated, not trusted.
    let (games, error) = read_games(&rules(), &game[..game.len() - 2]);
    assert!(games.is_empty());
    assert_eq!(error, Some(RecordError::Truncated));
}

/// The small board of these tests: radius 2, three pieces a side, and one point wins.
fn small() -> Ruleset {
    Ruleset::new(Params {
        radius: 2,
        pieces_per_side: 3,
        start_row: 2,
        points_to_win: 1,
        ..Params::default()
    })
    .expect("a valid ruleset")
}

/// On the small board Athens strides from b1 onto the centre, c3; Sparta turns e5 away, and Athens
/// scores her point at the start of turn 3: she wins on the centre.
fn quick_win() -> GameRecord {
    let rules = small();
    let act =
        |text: &str| -> Action { rules.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}")) };
    GameRecord {
        seed: 9,
        decisions: vec![Decision::Action(act("b1-c3:N")), Decision::Action(act("e5:SW"))],
        samples: Vec::new(),
        outcome: Outcome { winner: Some(Side::Athens), reason: Reason::Centre },
        turns: 3,
        would_resign: None,
    }
}

#[test]
fn a_replay_follows_each_piece() {
    let rules = small();
    let replayed = quick_win().replay(&rules).expect("a legal game");
    let shown: Vec<String> = replayed.states.iter().map(|s| rules.show(s).to_string()).collect();
    assert_eq!(
        shown,
        [
            "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* SHc5S4* SHd5S4* SHe5S4*",
            "S M 2 0-0 AHa1N4* AHc1N4* AHc3N4 SHc5S4* SHd5S4* SHe5S4*",
            "A E 3 1-0 AHa1N4* AHc1N4* AHc3N4 SHc5S4* SHd5S4* SHe5SW4* = A centre",
        ]
    );
    let board = rules.board();
    let tile = |name: &str| board.parse_tile(name).expect("a tile of the small board");
    // Identities follow the start's tile order, Athens first: a1 0, b1 1, c1 2, c5 3, d5 4, e5 5.
    assert_eq!(replayed.id(0, tile("b1")), Some(1));
    assert_eq!(replayed.id(0, tile("e5")), Some(5));
    assert_eq!(replayed.id(1, tile("b1")), None, "b1 left");
    assert_eq!(replayed.id(1, tile("c3")), Some(1), "for the centre");
    assert_eq!(replayed.id(2, tile("c3")), Some(1));
    assert_eq!(replayed.id(2, tile("e5")), Some(5), "a turn keeps its tile");
    assert_eq!(replayed.alive, [true; 6]);
    assert_eq!(replayed.survives(1, tile("c3")), Some(true));
    assert_eq!(replayed.survives(1, tile("b1")), None, "nobody stands there");
    assert_eq!(replayed.id(3, tile("c3")), None, "no fourth position");
}

/// Within what the records' `f32` probabilities allow: 0.9 is stored as `0.899_999_976`.
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
#[expect(clippy::float_cmp, reason = "an entropy with nothing to draw from is exactly 0")]
fn entropy_in_nats() {
    assert!(close(entropy(&[1.0, 1.0, 1.0, 1.0]), 4.0_f64.ln()));
    assert!(close(entropy(&[3.0, 1.0]), -(0.75 * 0.75_f64.ln() + 0.25 * 0.25_f64.ln())));
    assert!(close(entropy(&[0.9, 0.1]), -(0.9 * 0.9_f64.ln() + 0.1 * 0.1_f64.ln())));
    assert_eq!(entropy(&[1.0, 0.0, 0.0]), 0.0, "a sure thing");
    assert_eq!(entropy(&[]), 0.0);
    assert_eq!(entropy(&[0.0, 0.0]), 0.0, "no weight");
    assert_eq!(entropy(&[-1.0, 2.0]), 0.0, "a negative weight counts for nothing");
}

#[test]
fn a_games_sharpness_by_side() {
    // The quick win with two lessons: Athens' move at ply 0 as visit shares 3 and 1, and Sparta's at ply
    // 1 as an improved policy of 0.9 and 0.1 over visits 2 and 2 (design-gumbel M10).
    let rules = small();
    let act =
        |text: &str| -> Action { rules.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}")) };
    let mut record = quick_win();
    record.samples = vec![
        Sample {
            ply: 0,
            value: 0.125,
            lesson: Lesson::Move(vec![(act("b1-c3:N"), 3), (act("a1:NE"), 1)]),
        },
        Sample {
            ply: 1,
            value: -0.25,
            lesson: Lesson::Improved(vec![(act("e5:SW"), 2, 0.9), (act("c5-c4:S"), 2, 0.1)]),
        },
        Sample { ply: 1, value: 0.0, lesson: Lesson::Blind([vec![0.5, 0.5], vec![1.0]]) },
    ];
    let [athens, sparta] = record.sharpness(&rules).expect("a legal game");
    let h31 = -(0.75 * 0.75_f64.ln() + 0.25 * 0.25_f64.ln());
    assert_eq!(athens.lessons, 1);
    assert!(close(athens.target_entropy, h31) && close(athens.visit_entropy, h31));
    assert!(close(athens.top_target, 0.75));
    assert_eq!(sparta.lessons, 1, "the blind pick is no move lesson");
    assert!(close(sparta.target_entropy, -(0.9 * 0.9_f64.ln() + 0.1 * 0.1_f64.ln())));
    assert!(close(sparta.visit_entropy, 2.0_f64.ln()));
    assert!(close(sparta.top_target, 0.9));
    assert_eq!(quick_win().sharpness(&rules), Ok([Sharpness::default(); 2]), "no lessons");
    let mut past = record.clone();
    past.samples[0].ply = 9;
    assert_eq!(past.sharpness(&rules), Err(RecordError::Malformed("ply")));
}

#[test]
fn a_replay_finds_a_decision_the_position_does_not_offer() {
    let rules = small();
    let mut record = quick_win();
    record.decisions.insert(1, Decision::Picks([0, 0]));
    assert_eq!(
        record.replay(&rules).map(|_| ()),
        Err(RecordError::Illegal(1)),
        "no combat is pending"
    );
    let mut record = quick_win();
    record.decisions[0] = Decision::Action(rules.parse("a1-b1:N").expect("an action"));
    assert_eq!(record.replay(&rules).map(|_| ()), Err(RecordError::Illegal(0)), "b1 is taken");
}
