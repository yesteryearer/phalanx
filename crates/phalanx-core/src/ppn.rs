//! Phalanx Position Notation (spec 5.5): `<side> <phase> <turn> <points> <piece>...[ = <result> <reason>]`.

use core::fmt;

use crate::notation::{Notation, ParseError, ParseErrorKind};
use crate::ruleset::Ruleset;
use crate::state::{Phase, Side, State};

impl Notation for State {
    fn write(&self, rules: &Ruleset, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let board = rules.board();
        let phase = match self.phase {
            Phase::Move => 'M',
            Phase::Combat => 'C',
            Phase::Over(_) => 'E',
        };
        write!(
            out,
            "{} {phase} {} {}-{}",
            self.to_act().letter(),
            self.turn,
            self.points[0],
            self.points[1]
        )?;
        for side in Side::BOTH {
            for p in self.pieces(side) {
                let (name, facing) = (board.name(p.tile), p.facing.code());
                write!(out, " {}{}{name}{facing}{}", side.letter(), p.kind.letter(), p.health)?;
            }
        }
        if let Phase::Over(outcome) = self.phase {
            let result = outcome.winner.map_or('D', Side::letter);
            write!(out, " = {result} {}", outcome.reason.code())?;
        }
        Ok(())
    }

    fn parse(rules: &Ruleset, text: &str) -> Result<State, ParseError> {
        let _ = (rules, text);
        Err(ParseError { at: 0, kind: ParseErrorKind::Expected("side") })
    }
}
