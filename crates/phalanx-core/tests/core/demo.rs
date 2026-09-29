//! Demo parity (spec 11.2): every board of the rules demo, exactly as the page's own rules code computes
//! it (`tests/reference/demo.tsv`, from `spec/explorations/v2-check/fixtures.js`). Attack is in half-points.

use phalanx_core::{
    Assignment, Group, Hit, Options, Params, Pick, Ruleset, Side, State, Strike, Tile,
};

const DEMO: &str = include_str!("../../../../tests/reference/demo.tsv");

/// Rules v2 without the centre's bonus, which came after the demo, and with room for the demo's
/// largest army: "Three ranks against two" has 15 Athenians. The demo computes v2's support rule, so its
/// parity is v2's (design-v3-diogenes-v0.2 M8).
fn rules() -> Ruleset {
    Ruleset::new(Params { pieces_per_side: 16, start_row: 2, centre: 0, ..Params::v2() }).unwrap()
}

fn strike_text(rules: &Ruleset, s: Strike, possible: bool) -> String {
    let b = rules.board();
    let group = match s.group {
        Group::Front => 'F',
        Group::Side => 'S',
        Group::Rear => 'R',
    };
    let mark = if possible { "?" } else { "" };
    format!("{}>{}:{group}{}{mark}", b.name(s.attacker), b.name(s.defender), s.attack)
}

/// Each side's picks when every chooser that can strike `defender` does (`most`), or none does.
fn picks(rules: &Ruleset, s: &State, defender: Tile, most: bool) -> [Assignment; 2] {
    let mut out = [Assignment::new(), Assignment::new()];
    for st in rules.strikers(s).as_slice() {
        if let Options::Two { left, right } = st.options {
            let target = if most {
                if right == defender { right } else { left }
            } else if left == defender {
                right
            } else {
                left
            };
            assert!(
                out[usize::from(st.side == Side::Sparta)].insert(Pick { striker: st.tile, target })
            );
        }
    }
    out
}

fn hit_text(hit: Option<&Hit>) -> String {
    hit.map_or("-".into(), |h| format!("{},{},{}", h.attack, h.armor, h.damage))
}

#[test]
fn every_demo_board_is_as_the_demo_computes_it() {
    let rules = rules();
    let b = rules.board();
    let (mut boards, mut strikes_seen, mut rows_seen) = (0, 0, 0);
    for line in DEMO.lines().filter(|l| !l.starts_with('#')) {
        let [title, ppn, bonuses, supports, strikes, tallies] =
            line.split('\t').collect::<Vec<_>>()[..]
        else {
            panic!("six columns: {line}")
        };
        let s: State = rules.parse(ppn).unwrap_or_else(|e| panic!("{title}: {e:?}"));
        let ours: Vec<String> = Side::BOTH
            .into_iter()
            .flat_map(|side| s.pieces(side))
            .filter_map(|p| {
                let bonus = rules.bonus(&s, p.tile).unwrap();
                (bonus.breadth + bonus.attack > 0)
                    .then(|| format!("{}:{}/{}", b.name(p.tile), bonus.breadth, bonus.attack))
            })
            .collect();
        assert_eq!(ours.join(" "), bonuses, "{title}: bonuses");
        let mut ours: Vec<String> = rules
            .supports(&s)
            .map(|u| format!("{}>{}", b.name(u.supporter), b.name(u.supported)))
            .collect();
        ours.sort_unstable();
        assert_eq!(ours.join(" "), supports, "{title}: supports");
        let pending = rules.pending(&s);
        let mut ours: Vec<String> =
            pending.certain().iter().map(|&x| strike_text(&rules, x, false)).collect();
        for x in pending.possible() {
            ours.extend([x.left, x.right].map(|x| strike_text(&rules, x, true)));
        }
        ours.sort_unstable();
        assert_eq!(ours.join(" "), strikes, "{title}: strikes");
        strikes_seen += ours.len();
        let mut rows = Vec::new();
        for r in pending.ranges() {
            let [least, most] = [false, true].map(|most| {
                let [athens, sparta] = picks(&rules, &s, r.defender, most);
                let (_, report) = rules.resolve_combat(&s, &athens, &sparta).unwrap();
                report.hits().iter().find(|h| h.defender == r.defender).copied()
            });
            assert_eq!(
                (r.min, r.max),
                (least.map_or(0, |h| h.damage), most.map_or(0, |h| h.damage)),
                "{title}: {}'s range reaches both ends",
                b.name(r.defender)
            );
            rows.push(format!(
                "{}:{}/{}",
                b.name(r.defender),
                hit_text(least.as_ref()),
                hit_text(most.as_ref())
            ));
        }
        rows.sort_unstable();
        assert_eq!(rows.join(" "), tallies, "{title}: tallies");
        rows_seen += rows.len();
        boards += 1;
    }
    // Counted by the demo's own code, so the comparison cannot pass vacuously.
    assert_eq!((boards, strikes_seen, rows_seen), (17, 65, 49));
}
