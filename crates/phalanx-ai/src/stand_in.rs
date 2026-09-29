//! The stand-in picks (spec 7): the targets that kill the most, then deal the most damage, and on a tie
//! front-left in the side's own order. The one-move and uniform players pick this way; the search does not.

use phalanx_core::{Assignment, Options, Phase, Pick, Ruleset, Side, State, Strikers, Tile};

/// The most strikers with two options a side can have: one per piece, and a side has at most 16 (spec 4).
const MOST: usize = 16;

/// `side`'s stand-in picks for the combat pending in `s` (spec 7).
///
/// Of every way to send its strikers with two options, it takes the one that removes the most enemy
/// pieces, then deals them the most damage: each defender's hit tallied (spec 3.3) and counted only up to
/// its remaining health, so overkill counts for nothing (the owner's call, 2026-09-27). On a tie it takes
/// the smallest bit vector, where 0 sends a striker front-left and the first
/// striker in the side's own order is the most significant bit. The own order is tile order for Athens,
/// and for Sparta the tile order after the half turn, which is descending.
///
/// The other side's picks cannot change this side's hits, since only this side strikes its enemies, so
/// each way is scored with the other side's strikers all sent front-left. There are no picks outside
/// phase C, or for a side without such strikers.
pub fn stand_in(rules: &Ruleset, s: &State, side: Side) -> Assignment {
    if s.phase() != Phase::Combat {
        return Assignment::new();
    }
    let strikers = rules.strikers(s);
    // The side's strikers with two options, in its own order, with their front-left and front-right
    // targets.
    let mut choosers = [(Tile::default(), Tile::default(), Tile::default()); MOST];
    let mut k = 0;
    for st in strikers.choosers(side) {
        if let (Options::Two { left, right }, Some(slot)) = (st.options, choosers.get_mut(k)) {
            *slot = (st.tile, left, right);
            k += 1;
        }
    }
    if k == 0 {
        return Assignment::new();
    }
    let own = &mut choosers[..k];
    if side == Side::Sparta {
        own.reverse();
    }
    let others = all_left(&strikers, side.other());
    // An enemy piece's health before the combat; `None` for anything else.
    let enemy = |t: Tile| s.piece_at(t).filter(|&(owner, _)| owner != side).map(|(_, p)| p.health);
    let mut best: Option<((usize, u32), Assignment)> = None;
    for mask in 0..1u32 << k {
        // The last chooser in own order takes bit 0, so the first is the most significant.
        let mut mine = Assignment::new();
        for (bit, &(striker, left, right)) in own.iter().rev().enumerate() {
            let target = if (mask >> bit) & 1 == 0 { left } else { right };
            let _ = mine.insert(Pick { striker, target });
        }
        let (athens, sparta) =
            if side == Side::Athens { (&mine, &others) } else { (&others, &mine) };
        let Ok((_, report)) = rules.resolve_combat(s, athens, sparta) else { continue };
        let kills = report.removed().iter().filter(|&&t| enemy(t).is_some()).count();
        let damage: u32 = report
            .hits()
            .iter()
            .filter_map(|h| enemy(h.defender).map(|health| u32::from(h.damage.min(health))))
            .sum();
        // Strictly better only, so among equals the smallest mask stays.
        if best.as_ref().is_none_or(|(score, _)| (kills, damage) > *score) {
            best = Some(((kills, damage), mine));
        }
    }
    best.map_or_else(Assignment::new, |(_, picks)| picks)
}

/// `side`'s strikers with two options all sent front-left.
pub(crate) fn all_left(strikers: &Strikers, side: Side) -> Assignment {
    let mut picks = Assignment::new();
    for st in strikers.choosers(side) {
        if let Options::Two { left, .. } = st.options {
            let _ = picks.insert(Pick { striker: st.tile, target: left });
        }
    }
    picks
}

#[cfg(test)]
mod tests {
    use super::stand_in;
    use phalanx_core::{Ruleset, Side, State};

    /// `side`'s stand-in picks in notation, or an empty string for none.
    fn picks(ppn: &str, side: Side) -> String {
        let rules = Ruleset::default();
        let s: State = rules.parse(ppn).unwrap_or_else(|e| panic!("{ppn}: {e:?}"));
        let chosen = stand_in(&rules, &s, side);
        if chosen.picks().is_empty() {
            String::new()
        } else {
            rules.show(&(side, chosen)).to_string()
        }
    }

    /// The worked example (spec 3.9) after `g5-g6:NW`, with its combat pending.
    const AFTER: &str = "A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    #[test]
    fn more_damage_wins() {
        // g6 hits f6's side for 1, or g7's front for 0. e5 strikes at 6 half-points from the centre with
        // depth 1: 1 against e4's front armor of 2, 0 against d4's 3. Under v1 e5's choice was a tie.
        assert_eq!(picks(AFTER, Side::Athens), "A: g6>f6");
        assert_eq!(picks(AFTER, Side::Sparta), "S: e5>e4");
    }

    #[test]
    fn a_kill_beats_damage() {
        // f5's side takes 1 and it falls: one kill, 1 damage. e5's rear would take 2, and it would live.
        assert_eq!(picks("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1", Side::Athens), "A: e4>f5");
    }

    #[test]
    fn a_tie_goes_front_left() {
        // Either target's side takes 1.
        assert_eq!(picks("A C 5 0-0 AHe4N4 SHe5NE4 SHf5SE4", Side::Athens), "A: e4>e5");
    }

    #[test]
    fn ties_are_broken_in_the_sides_own_order() {
        // e8 supports e7 and d7, so each strikes at 3 half-points. e7 takes e6's side for 1 or d6's front
        // for 0; d7 takes d6's front, or c6's side for 1. One strike on d6 does 0 and both do 2. So both
        // spread (e7>e6, d7>c6) and both on d6 tie at 2. In Sparta's own order e7 comes first and takes
        // the most significant bit, so e7 goes front-left and d7 front-right. Tile order would have
        // sent both at d6.
        let position = "S C 8 0-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4";
        assert_eq!(picks(position, Side::Sparta), "S: d7>c6 e7>e6");
        // d6 does 0 to either member of Sparta's wall, whose fronts have armor 2.
        assert_eq!(picks(position, Side::Athens), "A: d6>d7");
    }

    #[test]
    fn overkill_counts_for_nothing() {
        // c2 supports c3 and d3, so each strikes at 3 half-points. c3 takes c4's front for 0 or d4's rear
        // for 2; d3 takes d4's rear for 2 or e4's side for 1. d4 has 1 health: either rear strike kills it,
        // and both tally 4. Capped, c3 at d4 and d3 at e4 score a kill and 1 + 1 damage, where both at d4
        // score a kill and 1. Uncapped, both at d4 would have won, 4 against 3.
        assert_eq!(
            picks("A C 9 0-0 AHc2N4 AHc3N4 AHd3N4 SHc4S4 SHd4N1 SHe4SE4", Side::Athens),
            "A: c3>d4 d3>e4"
        );
    }

    #[test]
    fn no_picks_without_a_choice() {
        let q39 = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";
        assert_eq!(picks(q39, Side::Athens), "", "no combat is pending");
        assert_eq!(picks("A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1", Side::Sparta), "", "no striker at all");
    }
}
