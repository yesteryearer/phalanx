//! End-of-turn rules (spec 3.5, 3.8): annihilation, the round limit, the scoring moment, and holding
//! the centre.

use core::cmp::Ordering;

use crate::hex::Dir;
use crate::ruleset::Ruleset;
use crate::state::{Outcome, Phase, Reason, Side, State};

/// Ends the turn after its combat (spec 3.5 steps 4–6): annihilation first, then the round limit, then
/// the next turn begins with its side's scoring moment. Returns the side that scored, if one did. No
/// scoring moment follows the last turn, because the round limit ends the game first.
pub(crate) fn finish(rules: &Ruleset, mut s: State) -> (State, Option<Side>) {
    let p = rules.params();
    let alive = Side::BOTH.map(|side| !s.pieces(side).is_empty());
    if alive != [true, true] {
        let winner = match alive {
            [true, false] => Some(Side::Athens),
            [false, true] => Some(Side::Sparta),
            _ => None,
        };
        s.phase = Phase::Over(Outcome { winner, reason: Reason::Annihilation });
        return (s, None);
    }
    if s.turn >= 2 * u16::from(p.round_limit) {
        s.phase = Phase::Over(Outcome { winner: adjudicate(&s), reason: Reason::RoundLimit });
        return (s, None);
    }
    s.turn += 1;
    s.phase = Phase::Move;
    let side = s.to_act();
    if !holds_centre(rules, &s, side) {
        return (s, None);
    }
    s.points[side.index()] += 1;
    if s.points(side) >= p.points_to_win {
        s.phase = Phase::Over(Outcome { winner: Some(side), reason: Reason::Centre });
    }
    (s, Some(side))
}

impl Ruleset {
    /// Whether `side` holds the centre (spec 3.8): one of its pieces stands on it, and no enemy piece stands
    /// on any of its six neighbours. The scoring moment scores a point for the side about to move exactly
    /// when it holds.
    pub fn holds_centre(&self, s: &State, side: Side) -> bool {
        holds_centre(self, s, side)
    }
}

/// Whether `side` holds the centre: one of its pieces stands on it and no enemy piece stands next to it.
pub(crate) fn holds_centre(rules: &Ruleset, s: &State, side: Side) -> bool {
    let board = rules.board();
    let centre = board.centre();
    let owner = |t| s.piece_at(t).map(|(owner, _)| owner);
    owner(centre) == Some(side)
        && Dir::ALL
            .iter()
            .all(|&d| board.neighbour(centre, d).is_none_or(|t| owner(t) != Some(side.other())))
}

/// The winner at the round limit: more points, then more pieces. `None` is a draw.
pub(crate) fn adjudicate(s: &State) -> Option<Side> {
    let standing = |side: Side| (s.points(side), s.pieces(side).len());
    match standing(Side::Athens).cmp(&standing(Side::Sparta)) {
        Ordering::Greater => Some(Side::Athens),
        Ordering::Less => Some(Side::Sparta),
        Ordering::Equal => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::assignment::Assignment;
    use crate::ruleset::{Params, Ruleset};
    use crate::state::{Side, State};

    fn after(rules: &Ruleset, ppn: &str, athens: &str, sparta: &str) -> (String, Option<Side>) {
        let parse = |text: &str| {
            if text.is_empty() {
                Assignment::new()
            } else {
                rules.parse::<(Side, Assignment)>(text).unwrap().1
            }
        };
        let s: State = rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"));
        let (next, report) = rules.resolve_combat(&s, &parse(athens), &parse(sparta)).unwrap();
        (rules.show(&next).to_string(), report.scored())
    }

    #[test]
    fn the_scoring_moment() {
        let r = Ruleset::default();
        assert_eq!(
            after(&r, "S C 10 3-0 AHe5N4 SHi9S4", "", ""),
            ("A M 11 4-0 AHe5N4 SHi9S4".into(), Some(Side::Athens))
        );
        assert_eq!(
            after(&r, "S C 10 4-0 AHe5N4 SHi9S4", "", ""),
            ("A E 11 5-0 AHe5N4 SHi9S4 = A centre".into(), Some(Side::Athens))
        );
        assert_eq!(
            after(&r, "S C 10 4-0 AHe5S4 SHe6N4", "", ""),
            ("A M 11 4-0 AHe5S4 SHe6N4".into(), None),
            "contested"
        );
        assert_eq!(
            after(&r, "A C 9 0-0 AHe5N4 SHi9S4", "", ""),
            ("S M 10 0-0 AHe5N4 SHi9S4".into(), None),
            "the side that just moved never scores"
        );
    }

    #[test]
    fn annihilation() {
        let r = Ruleset::default();
        // A cycle of strikes: e5 hits f5's side for 2 from the centre, f5 hits e4's side and e4 hits
        // d4's side for 1 each, and d4 hits e5's rear for 2. With 3 health e5 lives on 1; with 1, every
        // piece falls.
        let board = "A C 7 0-0 AHe4NW1 AHe5NE3 SHd4N1 SHf5S1";
        assert_eq!(after(&r, board, "", "").0, "A E 7 0-0 AHe5NE1 = A annihilation");
        let board = "A C 7 0-0 AHe4NW1 AHe5NE1 SHd4N1 SHf5S1";
        assert_eq!(after(&r, board, "", "").0, "A E 7 0-0 = D annihilation");
        assert_eq!(
            after(&r, "S C 120 0-0 AHe5N1 SHe6S4 SHf6S4", "A: e5>e6", "").0,
            "S E 120 0-0 SHe6S4 SHf6S4 = S annihilation",
            "annihilation comes before the round limit"
        );
    }

    #[test]
    fn the_round_limit() {
        let r = Ruleset::default();
        assert_eq!(
            after(&r, "S C 120 4-4 AHe5N4 SHh8S4 SHi9S4", "", ""),
            ("S E 120 4-4 AHe5N4 SHh8S4 SHi9S4 = S round-limit".into(), None),
            "no scoring after turn 120; pieces break the tie"
        );
        assert_eq!(
            after(&r, "S C 120 2-1 AHa2N4 SHh8S4 SHi9S4", "", "").0,
            "S E 120 2-1 AHa2N4 SHh8S4 SHi9S4 = A round-limit"
        );
        assert_eq!(
            after(&r, "S C 120 1-1 AHa2N4 SHi9S4", "", "").0,
            "S E 120 1-1 AHa2N4 SHi9S4 = D round-limit"
        );
    }

    #[test]
    fn a_one_round_game() {
        let r = Ruleset::new(Params { round_limit: 1, ..Params::default() }).unwrap();
        let empty = Assignment::new();
        let s = r.initial();
        let s = r.apply_action(&s, r.parse("a2:NE").unwrap()).unwrap();
        let (s, _) = r.resolve_combat(&s, &empty, &empty).unwrap();
        let s = r.apply_action(&s, r.parse("i8:SW").unwrap()).unwrap();
        let (s, _) = r.resolve_combat(&s, &empty, &empty).unwrap();
        assert_eq!(
            r.show(&s).to_string(),
            "S E 2 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2NE4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* \
             SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8SW4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4* = D round-limit"
        );
        assert_eq!(r.legal_actions(&s).count(), 0, "a finished game is terminal");
        assert!(r.apply_action(&s, r.parse("a2:N").unwrap()).is_err());
        assert!(r.resolve_combat(&s, &empty, &empty).is_err());
    }

    #[test]
    fn every_neighbour_of_the_centre_contests_it() {
        let r = Ruleset::default();
        // Whether Athens, to move, holds e5 with its pieces on `athens` and Sparta's on `sparta`.
        let holds = |athens: &[&str], sparta: &[&str]| {
            let mut pieces = Vec::new();
            for (letter, facing, names) in [('A', "N", athens), ('S', "S", sparta)] {
                let mut tiles: Vec<_> =
                    names.iter().map(|n| r.board().parse_tile(n).unwrap()).collect();
                tiles.sort_unstable();
                pieces.extend(
                    tiles.iter().map(|&t| format!("{letter}H{}{facing}4", r.board().name(t))),
                );
            }
            let s: State = r.parse(&format!("A M 11 0-0 {}", pieces.join(" "))).unwrap();
            r.holds_centre(&s, Side::Athens)
        };
        assert!(holds(&["e5"], &["i9"]));
        for t in ["d4", "e4", "d5", "f5", "e6", "f6"] {
            assert!(!holds(&["e5"], &[t]), "an enemy on {t} contests the centre");
            assert!(holds(&["e5", t], &["i9"]), "a friend on {t} does not");
        }
        assert!(holds(&["e5"], &["c3", "g5", "e7"]), "nor do enemies two tiles away");
        assert!(!holds(&["e4"], &["i9"]), "nobody holds an empty centre");
    }
}
