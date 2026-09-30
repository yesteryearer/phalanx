//! Game records (spec 5.6): tags, then one line per turn. A record is valid by construction: every turn
//! it holds has been replayed through the rules, so its text always replays.

use core::fmt;

use crate::action::{Action, ActionError};
use crate::assignment::Assignment;
use crate::combat::{AssignmentError, CombatReport};
use crate::cursor::Cursor;
use crate::marks::Marks;
use crate::notation::{ParseError, ParseErrorKind};
use crate::ruleset::{Ruleset, RulesetError};
use crate::state::{Outcome, Phase, Reason, Side, State};

/// What a record says about the people and the setting: the date, the players and the clock. The rules
/// give these labels no meaning; each may hold any text without a double quote, a backslash or a
/// control character.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Labels {
    /// The date, such as `2026-09-25`.
    pub date: String,
    /// Who played Athens.
    pub athens: String,
    /// Who played Sparta.
    pub sparta: String,
    /// The clock setting, such as `game 600`, `turn 30/15` or `off`.
    pub clock: String,
}

impl Labels {
    /// Each label with its tag, in record order.
    fn tags(&self) -> [(&'static str, &str); 4] {
        [
            ("Date", self.date.as_str()),
            ("Athens", self.athens.as_str()),
            ("Sparta", self.sparta.as_str()),
            ("Clock", self.clock.as_str()),
        ]
    }
}

/// One turn: the action, and each side's picks. A side with no choice to make has no picks, and
/// neither side has any while the turn's combat is pending.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Turn {
    /// The action.
    pub action: Action,
    /// Athens' picks, then Sparta's.
    pub picks: [Assignment; 2],
}

/// A game record (spec 5.6). It holds only turns the rules accept, so its text always replays.
///
/// ```
/// use phalanx_core::{Outcome, Reason, Record, Side};
///
/// let text = "\
/// [Game \"Phalanx\"]
/// [Ruleset \"phalanx-v4\"]
/// [Date \"2026-09-25\"]
/// [Athens \"Human\"]
/// [Sparta \"Human\"]
/// [Clock \"off\"]
/// [Result \"A\"]
/// [Reason \"centre\"]
/// [Position \"S M 10 4-0 AHe5N4 SHi9S4\"]
/// 10. i9:SW +A
/// ";
/// let record = Record::parse(text).unwrap();
/// assert_eq!(record.result(), Some(Outcome { winner: Some(Side::Athens), reason: Reason::Centre }));
/// assert_eq!(record.to_string(), text);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    rules: Ruleset,
    labels: Labels,
    position: Option<State>,
    turns: Vec<Turn>,
    /// What each turn's combat did; none yet for a combat still waiting for its picks.
    marks: Vec<Marks>,
    state: State,
    ended: Option<Outcome>,
}

/// Why a record, or a change to one, was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordErrorKind {
    /// Not the tag that belongs here, which the name gives: a tag missing, unknown or out of order.
    Tag(&'static str),
    /// A value the named tag does not allow.
    Value(&'static str),
    /// The ruleset id is not valid.
    Ruleset(RulesetError),
    /// The start position is not valid notation.
    Position(ParseError),
    /// The start position is not a valid position awaiting an action under the ruleset.
    Start,
    /// A turn line that is not canonical notation; the offset counts bytes within the line.
    Syntax(ParseError),
    /// A turn out of sequence: the number it should have.
    TurnNumber(u16),
    /// The action is not legal.
    Action(ActionError),
    /// The picks do not fit the combat.
    Assignment(AssignmentError),
    /// The last turn's combat is still waiting for its picks.
    Pending,
    /// The game is already over.
    Over,
    /// The result does not follow from the turns.
    Result,
    /// The marks are not what the turn's combat did (spec 5.4).
    Marks,
}

/// Why a record's text was refused, and the line at fault, counting from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordError {
    /// The line.
    pub line: usize,
    /// Why.
    pub kind: RecordErrorKind,
}

impl Record {
    /// An empty record of a game that starts from `position`, or from the ruleset's start.
    ///
    /// # Errors
    /// `Value` for a label with a forbidden character, naming its tag, and `Start` for a position that
    /// is not valid under `rules` or does not await an action.
    pub fn new(
        rules: Ruleset,
        labels: Labels,
        position: Option<State>,
    ) -> Result<Record, RecordErrorKind> {
        if let Some((tag, _)) = labels.tags().into_iter().find(|(_, text)| !is_label(text)) {
            return Err(RecordErrorKind::Value(tag));
        }
        let state = match position {
            None => rules.initial(),
            // A position from another ruleset does not survive printing and parsing under this one.
            Some(given)
                if given.phase() == Phase::Move
                    && rules.parse::<State>(&rules.show(&given).to_string()) == Ok(given) =>
            {
                given
            }
            Some(_) => return Err(RecordErrorKind::Start),
        };
        Ok(Record::empty(rules, labels, position, state))
    }

    /// A record with no turns yet, its game at `state`.
    fn empty(rules: Ruleset, labels: Labels, position: Option<State>, state: State) -> Record {
        Record { rules, labels, position, turns: Vec::new(), marks: Vec::new(), state, ended: None }
    }

    /// Plays a turn: `action`, then its combat with each side's `picks`, and returns what the combat
    /// did. When a side has a choice to make but neither side has picks, the combat stays pending until
    /// [`Record::assign`], and there is no report yet.
    ///
    /// # Errors
    /// `Over` once the game has ended, `Pending` while the last combat waits for its picks, `Action`
    /// for an illegal action and `Assignment` for picks that do not fit. The record is then unchanged.
    pub fn push(
        &mut self,
        action: Action,
        picks: [Assignment; 2],
    ) -> Result<Option<CombatReport>, RecordErrorKind> {
        use RecordErrorKind as K;
        if self.result().is_some() {
            return Err(K::Over);
        }
        if self.state.phase() == Phase::Combat {
            return Err(K::Pending);
        }
        let combat = self.rules.apply_action(&self.state, action).map_err(K::Action)?;
        let strikers = self.rules.strikers(&combat);
        let pending = picks.iter().all(|a| a.picks().is_empty())
            && Side::BOTH.into_iter().any(|side| strikers.choosers(side).next().is_some());
        let (state, report) = if pending {
            (combat, None)
        } else {
            let (next, report) =
                self.rules.resolve_combat(&combat, &picks[0], &picks[1]).map_err(K::Assignment)?;
            (next, Some(report))
        };
        self.state = state;
        self.turns.push(Turn { action, picks });
        self.marks.push(report.as_ref().map(Marks::of).unwrap_or_default());
        Ok(report)
    }

    /// Completes the pending combat with each side's picks, and returns what it did.
    ///
    /// # Errors
    /// `Over` once the game has ended, and `Assignment` for picks that do not fit or when no combat is
    /// pending. The record is then unchanged.
    pub fn assign(&mut self, picks: [Assignment; 2]) -> Result<CombatReport, RecordErrorKind> {
        if self.result().is_some() {
            return Err(RecordErrorKind::Over);
        }
        let (state, report) = self
            .rules
            .resolve_combat(&self.state, &picks[0], &picks[1])
            .map_err(RecordErrorKind::Assignment)?;
        if let Some(turn) = self.turns.last_mut() {
            turn.picks = picks;
        }
        if let Some(marks) = self.marks.last_mut() {
            *marks = Marks::of(&report);
        }
        self.state = state;
        Ok(report)
    }

    /// Ends the game by time or resignation (spec 8): results the session decides, not the rules.
    ///
    /// # Errors
    /// `Over` once the game has ended, and `Result` for any other reason, or for a resignation without
    /// a winner.
    pub fn finish(&mut self, outcome: Outcome) -> Result<(), RecordErrorKind> {
        if self.result().is_some() {
            return Err(RecordErrorKind::Over);
        }
        match (outcome.reason, outcome.winner) {
            (Reason::Time, _) | (Reason::Resignation, Some(_)) => {
                self.ended = Some(outcome);
                Ok(())
            }
            _ => Err(RecordErrorKind::Result),
        }
    }

    /// Parses a record's canonical text, replaying every turn. A turn line may leave out its marks, as
    /// records written before them do; marks it has must be what the turn's combat did.
    ///
    /// # Errors
    /// The first line at fault, and why.
    pub fn parse(text: &str) -> Result<Record, RecordError> {
        use RecordErrorKind as K;
        let at = |line: usize, kind: K| RecordError { line, kind };
        let mut rows: Vec<&str> = text.split('\n').collect();
        let tail = rows.pop().unwrap_or_default();
        if !tail.is_empty() {
            let missing = ParseError { at: tail.len(), kind: ParseErrorKind::Expected("newline") };
            return Err(at(rows.len() + 1, K::Syntax(missing)));
        }
        let tag = |index: usize, name: &'static str| {
            rows.get(index)
                .and_then(|row| {
                    row.strip_prefix('[')?
                        .strip_prefix(name)?
                        .strip_prefix(" \"")?
                        .strip_suffix("\"]")
                })
                .ok_or(at(index + 1, K::Tag(name)))
        };
        let label = |index: usize, name: &'static str| {
            let text = tag(index, name)?;
            if is_label(text) { Ok(text.to_owned()) } else { Err(at(index + 1, K::Value(name))) }
        };
        if tag(0, "Game")? != "Phalanx" {
            return Err(at(1, K::Value("Game")));
        }
        let rules: Ruleset = tag(1, "Ruleset")?.parse().map_err(|e| at(2, K::Ruleset(e)))?;
        let labels = Labels {
            date: label(2, "Date")?,
            athens: label(3, "Athens")?,
            sparta: label(4, "Sparta")?,
            clock: label(5, "Clock")?,
        };
        let mut next = 6;
        let result_line = next + 1;
        let claimed = match tag(next, "Result")? {
            "*" => None,
            result @ ("A" | "S" | "D") => {
                next += 1;
                let reason = Reason::from_code(tag(next, "Reason")?)
                    .ok_or(at(next + 1, K::Value("Reason")))?;
                let winner = match result {
                    "A" => Some(Side::Athens),
                    "S" => Some(Side::Sparta),
                    _ => None,
                };
                Some(Outcome { winner, reason })
            }
            _ => return Err(at(result_line, K::Value("Result"))),
        };
        next += 1;
        let position = if rows.get(next).is_some_and(|row| row.starts_with("[Position ")) {
            let setup: State =
                rules.parse(tag(next, "Position")?).map_err(|e| at(next + 1, K::Position(e)))?;
            if setup.phase() != Phase::Move {
                return Err(at(next + 1, K::Start));
            }
            next += 1;
            Some(setup)
        } else {
            None
        };
        let state = position.unwrap_or_else(|| rules.initial());
        let mut record = Record::empty(rules, labels, position, state);
        for (index, row) in rows.iter().enumerate().skip(next) {
            let line = index + 1;
            if record.state.phase() == Phase::Combat {
                return Err(at(line - 1, K::Pending));
            }
            if record.result().is_some() {
                return Err(at(line, K::Over));
            }
            let (number, action, picks, marks) =
                turn_line(&record.rules, row).map_err(|e| at(line, K::Syntax(e)))?;
            if number != record.state.turn() {
                return Err(at(line, K::TurnNumber(record.state.turn())));
            }
            let report = record.push(action, picks).map_err(|kind| at(line, kind))?;
            if marks.is_some() && marks != report.as_ref().map(Marks::of) {
                return Err(at(line, K::Marks));
            }
        }
        // A combat may stay pending at the end only while the game goes on, or after time or a
        // resignation ended it mid-turn.
        let stopped = matches!(
            claimed,
            None | Some(Outcome { reason: Reason::Time | Reason::Resignation, .. })
        );
        if record.state.phase() == Phase::Combat && !stopped {
            return Err(at(rows.len(), K::Pending));
        }
        match (record.state.outcome(), claimed) {
            (None, Some(outcome)) => {
                record.finish(outcome).map_err(|_| at(result_line, K::Result))?;
            }
            (ended, outcome) if ended != outcome => return Err(at(result_line, K::Result)),
            _ => {}
        }
        Ok(record)
    }

    /// The ruleset.
    pub const fn rules(&self) -> &Ruleset {
        &self.rules
    }

    /// The labels.
    pub const fn labels(&self) -> &Labels {
        &self.labels
    }

    /// The start position, when the game did not begin from the ruleset's start.
    pub const fn position(&self) -> Option<&State> {
        self.position.as_ref()
    }

    /// The turns, in order.
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// The position after the last turn: in phase C while its combat waits for picks.
    pub const fn state(&self) -> &State {
        &self.state
    }

    /// How the game ended, by the rules or by time or resignation; `None` while it goes on.
    pub fn result(&self) -> Option<Outcome> {
        self.state.outcome().or(self.ended)
    }
}

impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rules = &self.rules;
        writeln!(f, "[Game \"Phalanx\"]")?;
        writeln!(f, "[Ruleset \"{rules}\"]")?;
        for (tag, text) in self.labels.tags() {
            writeln!(f, "[{tag} \"{text}\"]")?;
        }
        match self.result() {
            None => writeln!(f, "[Result \"*\"]")?,
            Some(outcome) => {
                writeln!(f, "[Result \"{}\"]", outcome.winner.map_or('D', Side::letter))?;
                writeln!(f, "[Reason \"{}\"]", outcome.reason.code())?;
            }
        }
        if let Some(setup) = &self.position {
            writeln!(f, "[Position \"{}\"]", rules.show(setup))?;
        }
        let first = self.position.unwrap_or_else(|| rules.initial()).turn();
        for ((turn, marks), number) in self.turns.iter().zip(&self.marks).zip(first..) {
            write!(f, "{number}. {}", rules.show(&turn.action))?;
            for (side, picks) in Side::BOTH.into_iter().zip(turn.picks) {
                if !picks.picks().is_empty() {
                    write!(f, " [{}]", rules.show(&(side, picks)))?;
                }
            }
            if !marks.is_empty() {
                write!(f, " {}", rules.show(marks))?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

/// A turn line's number, action, picks, and marks if it has them.
type TurnLine = (u16, Action, [Assignment; 2], Option<Marks>);

/// Parses a turn line: `<n>. <action>`, then ` [A: …]` and ` [S: …]` for the sides with picks, then
/// the marks, if the line has them.
fn turn_line(rules: &Ruleset, text: &str) -> Result<TurnLine, ParseError> {
    use ParseErrorKind::{Duplicate, Expected, NotCanonical, OutOfRange};
    let mut c = Cursor::new(text);
    let number = u16::try_from(c.number("turn")?).map_err(|_| Cursor::error_at(0, OutOfRange))?;
    c.expect(b'.', ".")?;
    c.expect(b' ', "space")?;
    let start = c.at();
    let end = text[start..].find(' ').map_or(text.len(), |offset| start + offset);
    let action = rules
        .parse::<Action>(&text[start..end])
        .map_err(|e| Cursor::error_at(start + e.at, e.kind))?;
    c.advance(end - start);
    let mut picks = [Assignment::new(), Assignment::new()];
    let mut last: Option<Side> = None;
    while !c.is_done() {
        c.expect(b' ', "space")?;
        if matches!(c.peek(), Some(b'x' | b'+')) {
            // The marks end the line.
            let open = c.at();
            let marks = rules
                .parse::<Marks>(&text[open..])
                .map_err(|e| Cursor::error_at(open + e.at, e.kind))?;
            return Ok((number, action, picks, Some(marks)));
        }
        c.expect(b'[', "[")?;
        let open = c.at();
        let close = text[open..]
            .find(']')
            .map(|offset| open + offset)
            .ok_or(Cursor::error_at(text.len(), Expected("]")))?;
        let (side, assignment) = rules
            .parse::<(Side, Assignment)>(&text[open..close])
            .map_err(|e| Cursor::error_at(open + e.at, e.kind))?;
        match last {
            Some(previous) if previous == side => return Err(Cursor::error_at(open, Duplicate)),
            Some(previous) if previous > side => return Err(Cursor::error_at(open, NotCanonical)),
            _ => {}
        }
        picks[side.index()] = assignment;
        last = Some(side);
        c.advance(close + 1 - open);
    }
    Ok((number, action, picks, None))
}

/// Whether `text` may stand in a tag: no double quote, backslash or control character.
fn is_label(text: &str) -> bool {
    !text.chars().any(|ch| ch == '"' || ch == '\\' || ch.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Tile;
    use crate::ruleset::Params;

    /// The worked example (spec 3.9), Athens to move.
    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    const HEADER: &str = "[Game \"Phalanx\"]\n[Ruleset \"phalanx-v4\"]\n[Date \"2026-09-26\"]\n[Athens \"Human\"]\n[Sparta \"Computer: one-move, seed 12345\"]\n[Clock \"turn 30/15\"]\n";

    fn labels() -> Labels {
        Labels {
            date: "2026-09-26".into(),
            athens: "Human".into(),
            sparta: "Computer: one-move, seed 12345".into(),
            clock: "turn 30/15".into(),
        }
    }

    /// Golden (a): four quiet turns from the start, unfinished.
    pub(super) fn opening() -> String {
        format!("{HEADER}[Result \"*\"]\n1. c2-c3:N\n2. g8-g7:S\n3. c3-c4:N\n4. g7-g6:S\n")
    }

    /// Golden (b): the worked example from its position, with both sides' picks.
    pub(super) fn worked_example() -> String {
        format!(
            "{HEADER}[Result \"*\"]\n[Position \"{Q39}\"]\n23. g5-g6:NW [A: g6>f6] [S: e5>e4]\n"
        )
    }

    /// Golden (c): Athens starts turn 11 on the centre for its fifth point.
    pub(super) fn centre_win() -> String {
        format!(
            "{HEADER}[Result \"A\"]\n[Reason \"centre\"]\n[Position \"S M 10 4-0 AHe5N4 SHi9S4\"]\n10. i9:SW +A\n"
        )
    }

    /// Golden (d)'s start: Athens' e5 on its last health between two Spartans, and e6 on its last.
    const FALLS: &str = "S M 10 0-0 AHa1N4 AHe5N1 SHe4N4 SHe6S1 SHi9S4";

    /// Golden (d): e5 and e6 fall together, and nobody holds the centre.
    pub(super) fn falls() -> String {
        format!("{HEADER}[Result \"*\"]\n[Position \"{FALLS}\"]\n10. i9:SW xe5 xe6\n")
    }

    /// Golden (e)'s start: only e6, on its last health, keeps Athens from holding the centre.
    const FALL_AND_POINT: &str = "S M 10 4-0 AHe5N4 SHe6S1 SHi9S4";

    /// Golden (e): e6 falls, and Athens holds the centre for its fifth point.
    pub(super) fn fall_and_point() -> String {
        format!(
            "{HEADER}[Result \"A\"]\n[Reason \"centre\"]\n[Position \"{FALL_AND_POINT}\"]\n10. i9:SW xe6 +A\n"
        )
    }

    fn act(rules: &Ruleset, text: &str) -> Action {
        rules.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
    }

    fn picks(rules: &Ruleset, athens: &str, sparta: &str) -> [Assignment; 2] {
        [athens, sparta].map(|text| {
            if text.is_empty() {
                Assignment::new()
            } else {
                rules
                    .parse::<(Side, Assignment)>(text)
                    .unwrap_or_else(|e| panic!("{text}: {e:?}"))
                    .1
            }
        })
    }

    fn tile(rules: &Ruleset, name: &str) -> Tile {
        rules.board().parse_tile(name).unwrap()
    }

    /// No picks for either side.
    fn no_picks() -> [Assignment; 2] {
        [Assignment::new(); 2]
    }

    #[test]
    fn a_record_from_before_rules_v3_replays_under_v2() {
        // Every record before rules v3 says phalanx-v2 (design-v3-diogenes-v0.2 V2): it still parses,
        // under v2's support rule and the weakest direction's tally, and prints back byte for byte.
        let text = opening().replace("phalanx-v4", "phalanx-v2");
        assert_ne!(text, opening());
        let record = Record::parse(&text).expect("a v2 record");
        let params = record.rules().params();
        assert_eq!(params.support, crate::ruleset::SupportRule::Front);
        assert_eq!(params.tally, crate::ruleset::TallyRule::Weakest);
        assert_eq!(record.to_string(), text);
    }

    #[test]
    fn a_record_from_before_rules_v4_replays_under_v3() {
        // The games recorded under rules v3 say phalanx-v3 (design-v4 A2): they still parse, under the
        // weakest direction's tally, and print back byte for byte.
        let text = opening().replace("phalanx-v4", "phalanx-v3");
        assert_ne!(text, opening());
        let record = Record::parse(&text).expect("a v3 record");
        let params = record.rules().params();
        assert_eq!(params.support, crate::ruleset::SupportRule::Same);
        assert_eq!(params.tally, crate::ruleset::TallyRule::Weakest);
        assert_eq!(record.to_string(), text);
    }

    #[test]
    fn the_goldens_are_built_and_printed_exactly() {
        let rules = Ruleset::default();
        let mut a = Record::new(rules.clone(), labels(), None).unwrap();
        for text in ["c2-c3:N", "g8-g7:S", "c3-c4:N", "g7-g6:S"] {
            a.push(act(&rules, text), no_picks()).unwrap();
        }
        assert_eq!(a.to_string(), opening());
        assert_eq!(
            rules.show(a.state()).to_string(),
            "A M 5 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHd2N4* AHe2N4* AHf2N4* AHc4N4 \
             SHg6S4 SHd8S4* SHe8S4* SHf8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*"
        );
        assert_eq!(a.result(), None);
        assert_eq!(Record::parse(&opening()), Ok(a));

        let mut b = Record::new(rules.clone(), labels(), Some(rules.parse(Q39).unwrap())).unwrap();
        let report =
            b.push(act(&rules, "g5-g6:NW"), picks(&rules, "A: g6>f6", "S: e5>e4")).unwrap();
        assert_eq!(report.map(|r| r.removed().to_vec()), Some(Vec::new()), "nobody falls");
        assert_eq!(b.to_string(), worked_example());
        assert_eq!(
            rules.show(b.state()).to_string(),
            "S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N3 AHg6NW4 SHe5S1 SHc6S4 SHd6S4 SHf6S3 SHg7S4 SHe8S3"
        );
        assert_eq!((b.rules(), b.labels()), (&rules, &labels()));
        assert_eq!(b.position(), Some(&rules.parse::<State>(Q39).unwrap()));
        assert_eq!(Record::parse(&worked_example()), Ok(b));

        let start = rules.parse("S M 10 4-0 AHe5N4 SHi9S4").unwrap();
        let mut c = Record::new(rules.clone(), labels(), Some(start)).unwrap();
        c.push(act(&rules, "i9:SW"), no_picks()).unwrap();
        assert_eq!(c.to_string(), centre_win());
        assert_eq!(
            c.result(),
            Some(Outcome { winner: Some(Side::Athens), reason: Reason::Centre })
        );
        assert_eq!(rules.show(c.state()).to_string(), "A E 11 5-0 AHe5N4 SHi9SW4 = A centre");
        assert_eq!(Record::parse(&centre_win()), Ok(c));
    }

    #[test]
    fn each_turn_line_ends_with_what_its_combat_did() {
        let rules = Ruleset::default();
        // Golden (d): e4 strikes e5's rear, at 1 against armor −1, for 2; e5, at 2 from the centre,
        // strikes e6's front, armor 1, for 1; e6 strikes e5's front for nothing. Both fall, in tile
        // order, and no piece stands on the centre.
        let mut d =
            Record::new(rules.clone(), labels(), Some(rules.parse(FALLS).unwrap())).unwrap();
        let report = d.push(act(&rules, "i9:SW"), no_picks()).unwrap().unwrap();
        assert_eq!(report.removed(), [tile(&rules, "e5"), tile(&rules, "e6")]);
        assert_eq!(report.scored(), None);
        assert_eq!(d.to_string(), falls());
        assert_eq!(rules.show(d.state()).to_string(), "A M 11 0-0 AHa1N4 SHe4N4 SHi9SW4");
        assert_eq!(Record::parse(&falls()), Ok(d));
        // Golden (e): e6 falls the same way, so no Spartan stands beside the centre, and Athens
        // scores its fifth point at turn 11's scoring moment.
        let start = rules.parse(FALL_AND_POINT).unwrap();
        let mut e = Record::new(rules.clone(), labels(), Some(start)).unwrap();
        e.push(act(&rules, "i9:SW"), no_picks()).unwrap();
        assert_eq!(e.to_string(), fall_and_point());
        assert_eq!(rules.show(e.state()).to_string(), "A E 11 5-0 AHe5N4 SHi9SW4 = A centre");
        assert_eq!(Record::parse(&fall_and_point()), Ok(e));
    }

    #[test]
    fn a_combat_whose_picks_come_later_is_marked_once_they_do() {
        // The worked example with e5 on its last health: the 1 it takes from d4 and e4 fells it. The
        // picks are secret at first, as in a game in the browser, and the line gains its mark when
        // they are revealed; with e5 gone, nobody holds the centre.
        let rules = Ruleset::default();
        let start = Q39.replace("SHe5S2", "SHe5S1");
        let mut r =
            Record::new(rules.clone(), labels(), Some(rules.parse(&start).unwrap())).unwrap();
        assert_eq!(r.push(act(&rules, "g5-g6:NW"), no_picks()), Ok(None));
        let bare = format!("{HEADER}[Result \"*\"]\n[Position \"{start}\"]\n23. g5-g6:NW\n");
        assert_eq!(r.to_string(), bare);
        let report = r.assign(picks(&rules, "A: g6>f6", "S: e5>e4")).unwrap();
        assert_eq!((report.removed(), report.scored()), (&[tile(&rules, "e5")][..], None));
        let marked = bare.replace("23. g5-g6:NW", "23. g5-g6:NW [A: g6>f6] [S: e5>e4] xe5");
        assert_eq!(r.to_string(), marked);
        assert_eq!(Record::parse(&marked), Ok(r));
    }

    #[test]
    fn a_record_without_its_marks_replays_the_same_and_prints_with_them() {
        // Records written before the marks leave them out (spec 5.4).
        for (golden, marks) in
            [(centre_win(), " +A"), (falls(), " xe5 xe6"), (fall_and_point(), " xe6 +A")]
        {
            let bare = golden.replace(marks, "");
            assert_ne!(bare, golden);
            let record = Record::parse(&bare).unwrap_or_else(|e| panic!("{bare}: {e:?}"));
            assert_eq!(Record::parse(&golden), Ok(record.clone()));
            assert_eq!(record.to_string(), golden);
        }
    }

    #[test]
    fn marks_that_are_not_what_the_combat_did_are_refused() {
        let fails = |text: String, line: usize| {
            let refused = Err(RecordError { line, kind: RecordErrorKind::Marks });
            assert_eq!(Record::parse(&text), refused, "{text}");
        };
        // The lines: six tags, Result, Reason once the game is over, Position, then the turn.
        fails(centre_win().replace(" +A", " +S"), 10);
        fails(fall_and_point().replace(" xe6 +A", " xe6"), 10);
        fails(fall_and_point().replace(" xe6 +A", " +A"), 10);
        fails(falls().replace(" xe5 xe6", " xe5"), 9);
        fails(falls().replace(" xe5 xe6", " xe4 xe6"), 9);
        fails(falls().replace(" xe5 xe6", " xe5 xe6 +A"), 9);
        fails(opening().replace("1. c2-c3:N", "1. c2-c3:N xc3"), 8);
        // A combat still waiting for its picks has done nothing yet.
        fails(format!("{HEADER}[Result \"*\"]\n[Position \"{Q39}\"]\n23. g5-g6:NW xe5\n"), 9);
    }

    #[test]
    fn a_game_can_stop_mid_turn() {
        let rules = Ruleset::default();
        let mut r = Record::new(rules.clone(), labels(), Some(rules.parse(Q39).unwrap())).unwrap();
        assert_eq!(r.push(act(&rules, "g5-g6:NW"), no_picks()), Ok(None), "the combat waits");
        assert_eq!(r.state().phase(), Phase::Combat, "both sides owe a choice");
        assert_eq!(r.push(act(&rules, "e8:SW"), no_picks()), Err(RecordErrorKind::Pending));
        // Copied while the picks are secret, the record ends with the bare action.
        let pending = format!("{HEADER}[Result \"*\"]\n[Position \"{Q39}\"]\n23. g5-g6:NW\n");
        assert_eq!(r.to_string(), pending);
        assert_eq!(Record::parse(&pending), Ok(r.clone()));
        // Revealing the picks completes the turn.
        let mut revealed = r.clone();
        let report = revealed.assign(picks(&rules, "A: g6>f6", "S: e5>e4")).unwrap();
        assert_eq!(
            report.hits().iter().find(|h| h.defender == tile(&rules, "e5")).map(|h| h.damage),
            Some(1),
            "e5 takes 1"
        );
        assert_eq!(revealed.to_string(), worked_example());
        // Or Sparta's clock runs out first, and the bare action stays.
        r.finish(Outcome { winner: Some(Side::Athens), reason: Reason::Time }).unwrap();
        let timed_out = format!(
            "{HEADER}[Result \"A\"]\n[Reason \"time\"]\n[Position \"{Q39}\"]\n23. g5-g6:NW\n"
        );
        assert_eq!(r.to_string(), timed_out);
        assert_eq!(Record::parse(&timed_out), Ok(r.clone()));
        assert_eq!(r.assign(picks(&rules, "A: g6>f6", "S: e5>e4")), Err(RecordErrorKind::Over));
        assert_eq!(r.push(act(&rules, "e8:SW"), no_picks()), Err(RecordErrorKind::Over));
    }

    #[test]
    fn building_refuses_what_the_rules_refuse() {
        use RecordErrorKind as K;
        let rules = Ruleset::default();
        let quoted = Labels { sparta: "\"Leonidas\"".into(), ..labels() };
        assert_eq!(Record::new(rules.clone(), quoted, None), Err(K::Value("Sparta")));
        let combat = "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";
        assert_eq!(
            Record::new(rules.clone(), labels(), Some(rules.parse(combat).unwrap())),
            Err(K::Start)
        );
        let big = Ruleset::new(Params {
            radius: 8,
            start_row: 1,
            pieces_per_side: 1,
            ..Params::default()
        })
        .unwrap();
        assert_eq!(
            Record::new(rules.clone(), labels(), Some(big.initial())),
            Err(K::Start),
            "a position on another board"
        );
        let mut r = Record::new(rules.clone(), labels(), None).unwrap();
        assert_eq!(
            r.push(act(&rules, "c2-c3:S"), no_picks()),
            Err(K::Action(ActionError::IllegalFacing))
        );
        assert_eq!(
            r.push(act(&rules, "c2-c3:N"), picks(&rules, "A: c3>d4", "")),
            Err(K::Assignment(AssignmentError::Unexpected {
                side: Side::Athens,
                striker: tile(&rules, "c3")
            })),
            "nobody has a choice to make"
        );
        assert_eq!(
            r.assign(no_picks()),
            Err(K::Assignment(AssignmentError::WrongPhase)),
            "no combat is pending"
        );
        let centre = Outcome { winner: Some(Side::Athens), reason: Reason::Centre };
        assert_eq!(r.finish(centre), Err(K::Result), "only the rules end a game at the centre");
        let resigned = Outcome { winner: None, reason: Reason::Resignation };
        assert_eq!(r.finish(resigned), Err(K::Result), "a resignation has a winner");
        assert!(r.turns().is_empty(), "refusals change nothing");
        r.finish(Outcome { winner: None, reason: Reason::Time }).unwrap();
        assert_eq!(r.finish(Outcome { winner: None, reason: Reason::Time }), Err(K::Over));
        assert_eq!(r.result(), Some(Outcome { winner: None, reason: Reason::Time }));
    }

    #[test]
    fn refusals_name_their_line() {
        use ParseErrorKind::{Duplicate, Expected, NotCanonical};
        use RecordErrorKind as K;
        let rules = Ruleset::default();
        let fails = |text: String, line: usize, kind: K| {
            assert_eq!(Record::parse(&text), Err(RecordError { line, kind }), "{text}");
        };
        let syntax = |at, kind| K::Syntax(ParseError { at, kind });
        // Tags missing, unknown or out of order.
        fails(String::new(), 1, K::Tag("Game"));
        fails(
            opening().replace(
                "[Date \"2026-09-26\"]\n[Athens \"Human\"]",
                "[Athens \"Human\"]\n[Date \"2026-09-26\"]",
            ),
            3,
            K::Tag("Date"),
        );
        fails(opening().replace("[Date ", "[Event \"x\"]\n[Date "), 3, K::Tag("Date"));
        fails(opening().replace("[Result \"*\"]\n", ""), 7, K::Tag("Result"));
        fails(opening().replace("[Result \"*\"]", "[Result \"A\"]"), 8, K::Tag("Reason"));
        // Values the tags do not allow.
        fails(opening().replace("[Game \"Phalanx\"]", "[Game \"Chess\"]"), 1, K::Value("Game"));
        fails(
            opening().replace("phalanx-v4", "phalanx-v1"),
            2,
            K::Ruleset(RulesetError::Malformed),
        );
        fails(
            opening().replace("[Athens \"Human\"]", "[Athens \"Hu\\man\"]"),
            4,
            K::Value("Athens"),
        );
        fails(opening().replace("[Result \"*\"]", "[Result \"X\"]"), 7, K::Value("Result"));
        fails(
            opening().replace("[Result \"*\"]", "[Result \"A\"]\n[Reason \"checkmate\"]"),
            8,
            K::Value("Reason"),
        );
        fails(
            worked_example().replace(Q39, "A M 23"),
            8,
            K::Position(rules.parse::<State>("A M 23").unwrap_err()),
        );
        let combat = Q39.replacen("A M", "A C", 1).replace("AHg5N4", "AHg6NW4");
        fails(worked_example().replace(Q39, &combat), 8, K::Start);
        // Turn lines out of sequence, illegal, or not canonical.
        fails(opening().replace("3. c3-c4:N", "5. c3-c4:N"), 10, K::TurnNumber(3));
        fails(
            opening().replace("1. c2-c3:N", "1. c2-c3:S"),
            8,
            K::Action(ActionError::IllegalFacing),
        );
        fails(opening().replace("1. c2-c3:N", "01. c2-c3:N"), 8, syntax(0, NotCanonical));
        fails(
            opening().replace("1. c2-c3:N", "1. c2-c3:N {clk 0:09:58}"),
            8,
            syntax(11, Expected("[")),
        );
        let pair = "23. g5-g6:NW [A: g6>f6] [S: e5>e4]";
        fails(
            worked_example().replace(pair, "23. g5-g6:NW [S: e5>e4] [A: g6>f6]"),
            9,
            syntax(25, NotCanonical),
        );
        fails(
            worked_example().replace(pair, "23. g5-g6:NW [A: g6>f6] [A: g6>g7]"),
            9,
            syntax(25, Duplicate),
        );
        fails(opening().trim_end().to_owned(), 11, syntax(10, Expected("newline")));
        // Marks come last, each as their notation has it (spec 5.4).
        fails(centre_win().replace(" +A", " +X"), 10, syntax(11, Expected("side")));
        fails(falls().replace(" xe5 xe6", " xe6 xe5"), 9, syntax(14, NotCanonical));
        fails(worked_example().replace("NW [A:", "NW xe5 [A:"), 9, syntax(17, Expected("mark")));
        // Picks that are missing, or a combat left pending while the game goes on or ends by the rules.
        let missing = AssignmentError::Missing { side: Side::Sparta, striker: tile(&rules, "e5") };
        fails(worked_example().replace(" [S: e5>e4]", ""), 9, K::Assignment(missing));
        fails(
            worked_example().replace(" [A: g6>f6] [S: e5>e4]", "") + "24. e8:SW\n",
            9,
            K::Pending,
        );
        let claimed = worked_example()
            .replace(" [A: g6>f6] [S: e5>e4]", "")
            .replace("[Result \"*\"]", "[Result \"A\"]\n[Reason \"centre\"]");
        fails(claimed, 10, K::Pending);
        // Results the turns do not reach, and turns after the end.
        fails(centre_win().replace("[Result \"A\"]", "[Result \"S\"]"), 7, K::Result);
        fails(
            opening().replace("[Result \"*\"]", "[Result \"A\"]\n[Reason \"centre\"]"),
            7,
            K::Result,
        );
        fails(
            centre_win().replace("[Result \"A\"]\n[Reason \"centre\"]", "[Result \"*\"]"),
            7,
            K::Result,
        );
        fails(
            opening().replace("[Result \"*\"]", "[Result \"D\"]\n[Reason \"resignation\"]"),
            7,
            K::Result,
        );
        fails(centre_win() + "11. e5:NE\n", 11, K::Over);
    }
}

#[cfg(test)]
mod laws {
    use proptest::prelude::*;

    use super::tests::{centre_win, fall_and_point, falls, opening, worked_example};
    use super::*;

    /// The text with each turn line's marks taken off.
    fn without_marks(text: &str) -> String {
        text.lines()
            .map(|line| {
                let mut words: Vec<&str> = line.split(' ').collect();
                while !line.starts_with('[')
                    && words.len() > 2
                    && words.last().is_some_and(|w| w.starts_with('x') || w.starts_with('+'))
                {
                    words.pop();
                }
                words.join(" ") + "\n"
            })
            .collect()
    }

    proptest! {
        #[test]
        fn arbitrary_text_never_panics(text in "\\PC{0,300}") {
            let _ = Record::parse(&text);
        }

        #[test]
        fn mutated_records_never_panic(base in 0usize..5, at in any::<usize>(), byte in any::<u8>(), cut in any::<bool>()) {
            let goldens = [opening(), worked_example(), centre_win(), falls(), fall_and_point()];
            let mut bytes = goldens[base].clone().into_bytes();
            let at = at % bytes.len();
            if cut { bytes.remove(at); } else { bytes[at] = byte; }
            if let Ok(text) = String::from_utf8(bytes)
                && let Ok(record) = Record::parse(&text)
            {
                // It prints canonically: as its text, with any marks the text left out.
                let printed = record.to_string();
                prop_assert_eq!(without_marks(&printed), without_marks(&text));
                prop_assert_eq!(Record::parse(&printed), Ok(record));
            }
        }
    }
}
