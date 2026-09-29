//! Validated rule parameters and the board they imply (spec 4).

use core::fmt;
use core::str::FromStr;

use crate::board::{Board, MAX_RADIUS};
use crate::state::MAX_PIECES;

/// The numbers that define one kind of piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KindStats {
    /// Attack in points, before depth.
    pub attack: u8,
    /// Armor before the direction struck and breadth.
    pub armor: u8,
    /// Health at the start of the game.
    pub max_health: u8,
    /// The most tiles its first step may cover (spec 3.6): 2 lets a piece that has not stepped take a
    /// two-tile step, and 1 allows none.
    pub first_step: u8,
}

/// Which friends behind a piece support it (spec 3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SupportRule {
    /// A friend in one of the piece's rear tiles that has the piece in one of its own front tiles: rules
    /// v2's rule, under which a supporter faces the same way or is turned one corner in toward the piece.
    Front,
    /// A friend in one of the piece's rear tiles that faces exactly the same way: rules v3's rule
    /// (design-v3-diogenes-v0.2 V1). Such a friend always has the piece in a front tile.
    Same,
}

/// Every rule number (spec 4). `Default` is the standard ruleset, `phalanx-v3`, and [`Params::v2`] is
/// rules v2's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Params {
    /// Board radius: 4 by default, validated to `2..=8`.
    pub radius: u8,
    /// Pieces per side: 11 by default, filling two rows; at most 16, and at most what the rows from the
    /// starting row to the edge hold.
    pub pieces_per_side: u8,
    /// Distance of each starting row from the centre: 3 by default, validated to `1..=radius`.
    pub start_row: u8,
    /// The hoplite's numbers: attack 1, armor 0, health 4 and a first step of 2 tiles by default.
    pub hoplite: KindStats,
    /// Front armor for each flank with a wall partner: 1 by default, validated to `0..=3`.
    pub breadth: u8,
    /// Attack for each supporter, in half-points: 1 (that is, ½) by default, validated to `0..=4`.
    pub depth: u8,
    /// Attack for a piece on the centre tile, in half-points: 2 (that is, 1) by default, validated to
    /// `0..=4`.
    pub centre: u8,
    /// Points that win: 5 by default, validated to `1..=20`.
    pub points_to_win: u8,
    /// Round limit: 60 by default, validated to `1..=200`.
    pub round_limit: u8,
    /// Who supports a piece: rules v3's `Same` by default; `Front` is rules v2's.
    pub support: SupportRule,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            radius: 4,
            pieces_per_side: 11,
            start_row: 3,
            hoplite: KindStats { attack: 1, armor: 0, max_health: 4, first_step: 2 },
            breadth: 1,
            depth: 1,
            centre: 2,
            points_to_win: 5,
            round_limit: 60,
            support: SupportRule::Same,
        }
    }
}

impl Params {
    /// Rules v2's parameters, the ruleset `phalanx-v2`: the default's numbers with v2's support rule
    /// (design-v3-diogenes-v0.2 V2). Every game recorded before rules v3 replays under it.
    pub fn v2() -> Params {
        Params { support: SupportRule::Front, ..Params::default() }
    }
}

/// Why a set of parameters or a ruleset id was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesetError {
    /// The radius is outside `2..=8`.
    Radius(u8),
    /// None, more than 16, or more than the rows from the starting row to the edge hold.
    Pieces(u8),
    /// The starting row is outside `1..=radius`.
    StartRow(u8),
    /// Attack outside `1..=9`.
    Attack(u8),
    /// Armor above 8.
    Armor(u8),
    /// Health outside `1..=20`.
    Health(u8),
    /// A first step outside `1..=2` tiles.
    FirstStep(u8),
    /// Breadth above 3.
    Breadth(u8),
    /// Depth above 4.
    Depth(u8),
    /// The centre's attack above 4.
    Centre(u8),
    /// Points to win outside `1..=20`.
    PointsToWin(u8),
    /// Round limit outside `1..=200`.
    RoundLimit(u8),
    /// The text is not a ruleset id.
    Malformed,
    /// The text describes a valid ruleset but is not its canonical id.
    NotCanonical,
}

/// A validated ruleset and its board. Build it once and pass it by reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ruleset {
    params: Params,
    board: Board,
}

impl Ruleset {
    /// Validates the parameters (spec 4) and builds the board.
    ///
    /// # Errors
    /// The first parameter outside its range, checked in the order of the spec's table.
    pub fn new(params: Params) -> Result<Ruleset, RulesetError> {
        use RulesetError as E;
        let p = params;
        let check = |ok: bool, err: RulesetError| if ok { Ok(()) } else { Err(err) };
        check((2..=MAX_RADIUS).contains(&p.radius), E::Radius(p.radius))?;
        check((1..=p.radius).contains(&p.start_row), E::StartRow(p.start_row))?;
        let rows: usize = (p.start_row..=p.radius).map(|d| usize::from(2 * p.radius - d + 1)).sum();
        let most = rows.min(MAX_PIECES);
        check((1..=most).contains(&usize::from(p.pieces_per_side)), E::Pieces(p.pieces_per_side))?;
        check((1..=9).contains(&p.hoplite.attack), E::Attack(p.hoplite.attack))?;
        check(p.hoplite.armor <= 8, E::Armor(p.hoplite.armor))?;
        check((1..=20).contains(&p.hoplite.max_health), E::Health(p.hoplite.max_health))?;
        check((1..=2).contains(&p.hoplite.first_step), E::FirstStep(p.hoplite.first_step))?;
        check(p.breadth <= 3, E::Breadth(p.breadth))?;
        check(p.depth <= 4, E::Depth(p.depth))?;
        check(p.centre <= 4, E::Centre(p.centre))?;
        check((1..=20).contains(&p.points_to_win), E::PointsToWin(p.points_to_win))?;
        check((1..=200).contains(&p.round_limit), E::RoundLimit(p.round_limit))?;
        Ok(Ruleset { params, board: Board::new(p.radius) })
    }

    /// The parameters.
    pub const fn params(&self) -> &Params {
        &self.params
    }

    /// The board.
    pub const fn board(&self) -> &Board {
        &self.board
    }
}

impl Default for Ruleset {
    fn default() -> Ruleset {
        Ruleset { params: Params::default(), board: Board::new(4) }
    }
}

/// The ruleset id: `phalanx-v3` for the default, `phalanx-v2` for rules v2's parameters, otherwise the
/// canonical custom form, which spells the support rule only when it is rules v3's
/// (design-v3-diogenes-v0.2 M2).
impl fmt::Display for Ruleset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let p = &self.params;
        if *p == Params::default() {
            return f.write_str("phalanx-v3");
        }
        if *p == Params::v2() {
            return f.write_str("phalanx-v2");
        }
        let h = &p.hoplite;
        write!(
            f,
            "phalanx-custom:radius={},pieces={},row={},attack={},armor={},health={},first={},breadth={},depth={},centre={},points={},rounds={}",
            p.radius,
            p.pieces_per_side,
            p.start_row,
            h.attack,
            h.armor,
            h.max_health,
            h.first_step,
            p.breadth,
            p.depth,
            p.centre,
            p.points_to_win,
            p.round_limit
        )?;
        match p.support {
            SupportRule::Front => Ok(()),
            SupportRule::Same => f.write_str(",support=same"),
        }
    }
}

impl FromStr for Ruleset {
    type Err = RulesetError;

    fn from_str(text: &str) -> Result<Ruleset, RulesetError> {
        use RulesetError::{Malformed, NotCanonical};
        const KEYS: [&str; 12] = [
            "radius", "pieces", "row", "attack", "armor", "health", "first", "breadth", "depth",
            "centre", "points", "rounds",
        ];
        match text {
            "phalanx-v3" => return Ok(Ruleset::default()),
            "phalanx-v2" => return Ruleset::new(Params::v2()),
            _ => {}
        }
        let mut parts = text.strip_prefix("phalanx-custom:").ok_or(Malformed)?.split(',');
        let mut v = [0u8; 12];
        for (value, key) in v.iter_mut().zip(KEYS) {
            let digits = parts
                .next()
                .and_then(|part| part.strip_prefix(key))
                .and_then(|rest| rest.strip_prefix('='))
                .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
                .ok_or(Malformed)?;
            *value = digits.parse().map_err(|_| Malformed)?;
        }
        // An id without the key has rules v2's support. `support=front` parses, but only its unspelled
        // form is canonical.
        let support = match parts.next() {
            None | Some("support=front") => SupportRule::Front,
            Some("support=same") => SupportRule::Same,
            Some(_) => return Err(Malformed),
        };
        if parts.next().is_some() {
            return Err(Malformed);
        }
        let hoplite = KindStats { attack: v[3], armor: v[4], max_health: v[5], first_step: v[6] };
        let ruleset = Ruleset::new(Params {
            radius: v[0],
            pieces_per_side: v[1],
            start_row: v[2],
            hoplite,
            breadth: v[7],
            depth: v[8],
            centre: v[9],
            points_to_win: v[10],
            round_limit: v[11],
            support,
        })?;
        if ruleset.to_string() == text { Ok(ruleset) } else { Err(NotCanonical) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(change: impl FnOnce(&mut Params)) -> Result<Ruleset, RulesetError> {
        let mut p = Params::default();
        change(&mut p);
        Ruleset::new(p)
    }

    #[test]
    fn the_default_is_v3() {
        let r = Ruleset::new(Params::default()).unwrap();
        assert_eq!(r, Ruleset::default());
        let p = r.params();
        assert_eq!(
            (
                p.radius,
                p.pieces_per_side,
                p.start_row,
                p.breadth,
                p.depth,
                p.centre,
                p.points_to_win,
                p.round_limit
            ),
            (4, 11, 3, 1, 1, 2, 5, 60)
        );
        assert_eq!(p.hoplite, KindStats { attack: 1, armor: 0, max_health: 4, first_step: 2 });
        assert_eq!(p.support, SupportRule::Same);
        assert_eq!(r.board().tile_count(), 61);
        assert_eq!(r.to_string(), "phalanx-v3");
        assert_eq!("phalanx-v3".parse::<Ruleset>(), Ok(r));
    }

    /// Rules v2 keeps its id, so every game recorded under it still replays (design-v3-diogenes-v0.2 V2).
    #[test]
    fn v2_keeps_its_id() {
        let v2 = Ruleset::new(Params::v2()).unwrap();
        assert_eq!(v2.params().support, SupportRule::Front);
        assert_eq!(
            Params { support: SupportRule::Same, ..Params::v2() },
            Params::default(),
            "only the rule differs"
        );
        assert_eq!(v2.to_string(), "phalanx-v2");
        assert_eq!("phalanx-v2".parse::<Ruleset>(), Ok(v2));
        assert_ne!("phalanx-v2".parse::<Ruleset>(), "phalanx-v3".parse::<Ruleset>());
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        use RulesetError as E;
        assert_eq!(with(|p| p.radius = 1), Err(E::Radius(1)));
        assert_eq!(with(|p| p.radius = 9), Err(E::Radius(9)));
        assert_eq!(
            with(|p| p.pieces_per_side = 12),
            Err(E::Pieces(12)),
            "the rows at distances 3 and 4 hold 11"
        );
        assert_eq!(
            with(|p| {
                p.radius = 8;
                p.start_row = 1;
                p.pieces_per_side = 17;
            }),
            Err(E::Pieces(17)),
            "the rows hold 100, but a side has at most 16"
        );
        assert_eq!(with(|p| p.pieces_per_side = 0), Err(E::Pieces(0)));
        assert_eq!(with(|p| p.start_row = 5), Err(E::StartRow(5)));
        assert_eq!(with(|p| p.start_row = 0), Err(E::StartRow(0)));
        assert_eq!(with(|p| p.hoplite.attack = 0), Err(E::Attack(0)));
        assert_eq!(with(|p| p.hoplite.attack = 10), Err(E::Attack(10)));
        assert_eq!(with(|p| p.hoplite.armor = 9), Err(E::Armor(9)));
        assert_eq!(with(|p| p.hoplite.max_health = 0), Err(E::Health(0)));
        assert_eq!(with(|p| p.hoplite.max_health = 21), Err(E::Health(21)));
        assert_eq!(with(|p| p.hoplite.first_step = 0), Err(E::FirstStep(0)));
        assert_eq!(with(|p| p.hoplite.first_step = 3), Err(E::FirstStep(3)));
        assert_eq!(with(|p| p.breadth = 4), Err(E::Breadth(4)));
        assert_eq!(with(|p| p.depth = 5), Err(E::Depth(5)));
        assert_eq!(with(|p| p.centre = 5), Err(E::Centre(5)));
        assert_eq!(with(|p| p.points_to_win = 0), Err(E::PointsToWin(0)));
        assert_eq!(with(|p| p.points_to_win = 21), Err(E::PointsToWin(21)));
        assert_eq!(with(|p| p.round_limit = 0), Err(E::RoundLimit(0)));
        assert_eq!(with(|p| p.round_limit = 201), Err(E::RoundLimit(201)));
    }

    #[test]
    fn boundary_values_are_accepted() {
        for change in [
            (|p: &mut Params| p.radius = 8) as fn(&mut Params),
            |p| {
                p.radius = 2;
                p.start_row = 2;
                p.pieces_per_side = 3;
            },
            |p| p.pieces_per_side = 1,
            |p| p.pieces_per_side = 11,
            |p| {
                p.radius = 8;
                p.start_row = 1;
                p.pieces_per_side = 16;
            },
            |p| p.start_row = 1,
            |p| {
                p.start_row = 4;
                p.pieces_per_side = 5;
            },
            |p| p.hoplite.attack = 1,
            |p| p.hoplite.attack = 9,
            |p| p.hoplite.armor = 0,
            |p| p.hoplite.armor = 8,
            |p| p.hoplite.max_health = 1,
            |p| p.hoplite.max_health = 20,
            |p| p.hoplite.first_step = 1,
            |p| p.hoplite.first_step = 2,
            |p| p.breadth = 0,
            |p| p.breadth = 3,
            |p| p.depth = 0,
            |p| p.depth = 4,
            |p| p.centre = 0,
            |p| p.centre = 4,
            |p| p.points_to_win = 1,
            |p| p.points_to_win = 20,
            |p| p.round_limit = 1,
            |p| p.round_limit = 200,
        ] {
            assert!(with(change).is_ok());
        }
    }

    #[test]
    fn custom_ids() {
        let r = with(|p| {
            p.radius = 5;
            p.pieces_per_side = 7;
            p.start_row = 4;
        })
        .unwrap();
        let id = "phalanx-custom:radius=5,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60,support=same";
        assert_eq!(r.to_string(), id);
        assert_eq!(r.board().tile_count(), 91);
        assert_eq!(id.parse::<Ruleset>(), Ok(r));
        let single = with(|p| p.hoplite.first_step = 1).unwrap();
        let id = "phalanx-custom:radius=4,pieces=11,row=3,attack=1,armor=0,health=4,first=1,breadth=1,depth=1,centre=2,points=5,rounds=60,support=same";
        assert_eq!(single.to_string(), id, "a first step of one tile");
        assert_eq!(id.parse::<Ruleset>(), Ok(single));
    }

    #[test]
    fn non_canonical_and_malformed_ids_are_rejected() {
        use RulesetError as E;
        let default_long = "phalanx-custom:radius=4,pieces=11,row=3,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60";
        assert_eq!(
            default_long.parse::<Ruleset>(),
            Err(E::NotCanonical),
            "rules v2's, spelled out"
        );
        let v3_long = format!("{default_long},support=same");
        assert_eq!(v3_long.parse::<Ruleset>(), Err(E::NotCanonical), "the default, spelled out");
        let leading_zero = "phalanx-custom:radius=05,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60";
        assert_eq!(leading_zero.parse::<Ruleset>(), Err(E::NotCanonical));
        let invalid = "phalanx-custom:radius=9,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60";
        assert_eq!(invalid.parse::<Ruleset>(), Err(E::Radius(9)));
        for bad in [
            "",
            "phalanx-v1",
            "phalanx-custom:",
            "phalanx-custom:radius=5",
            "phalanx-custom:radius=5,pieces=7,row=4,attack=3,armor=2,health=4,wall=1,points=5,rounds=60",
            "phalanx-custom:radius=5,pieces=7,row=4,attack=1,armor=0,health=4,breadth=1,depth=1,points=5,rounds=60",
            "phalanx-custom:pieces=7,radius=5,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60",
            "phalanx-custom:radius=5,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60,",
            "phalanx-custom:radius=x,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60",
            "phalanx-custom:radius=999,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60",
            "phalanx-custom:radius=5,pieces=7,row=4,attack=1,armor=0,health=4,breadth=1,depth=1,centre=2,points=5,rounds=60",
        ] {
            assert_eq!(bad.parse::<Ruleset>(), Err(E::Malformed), "{bad:?}");
        }
    }

    /// Rules v3's support is a parameter, spelled in a custom id only when it is v3's, so that every id
    /// written before rules v3 keeps v2's support (design-v3-diogenes-v0.2 M2).
    #[test]
    fn the_support_rule_is_a_parameter() {
        use RulesetError as E;
        let v2 = "phalanx-custom:radius=5,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60";
        let v3 = format!("{v2},support=same");
        let small = with(|p| {
            p.radius = 5;
            p.pieces_per_side = 7;
            p.start_row = 4;
            p.support = SupportRule::Front;
        })
        .unwrap();
        let same = with(|p| {
            p.radius = 5;
            p.pieces_per_side = 7;
            p.start_row = 4;
            p.support = SupportRule::Same;
        })
        .unwrap();
        assert_eq!(small.to_string(), v2, "v2's support is not spelled");
        assert_eq!(same.to_string(), v3);
        assert_eq!(v2.parse::<Ruleset>(), Ok(small));
        assert_eq!(v3.parse::<Ruleset>(), Ok(same));
        assert_eq!(
            format!("{v2},support=front").parse::<Ruleset>(),
            Err(E::NotCanonical),
            "v2's support is canonical only unspelled"
        );
        for bad in
            ["support=", "support=x", "support=Same", "support=same,", "support=same,support=same"]
        {
            assert_eq!(format!("{v2},{bad}").parse::<Ruleset>(), Err(E::Malformed), "{bad:?}");
        }
        assert_eq!(format!("{v2}support=same").parse::<Ruleset>(), Err(E::Malformed), "no comma");
    }

    #[test]
    fn ids_round_trip_across_the_parameter_space() {
        for radius in 2..=MAX_RADIUS {
            for start_row in 1..=radius {
                let rows: u8 = (start_row..=radius).map(|d| 2 * radius - d + 1).sum();
                let most = rows.min(16);
                for pieces_per_side in [1, most.div_ceil(2), most] {
                    for (attack, armor, max_health, first_step, breadth, depth, centre) in
                        [(1, 0, 1, 1, 0, 0, 0), (1, 0, 4, 2, 1, 1, 2), (9, 8, 20, 2, 3, 4, 4)]
                    {
                        for support in [SupportRule::Front, SupportRule::Same] {
                            let p = Params {
                                radius,
                                pieces_per_side,
                                start_row,
                                hoplite: KindStats { attack, armor, max_health, first_step },
                                breadth,
                                depth,
                                centre,
                                points_to_win: 7,
                                round_limit: 200,
                                support,
                            };
                            let r = Ruleset::new(p).unwrap();
                            assert_eq!(r.to_string().parse::<Ruleset>(), Ok(r.clone()));
                            assert_eq!(r.board().radius(), radius);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod laws {
    use proptest::prelude::*;

    use super::*;

    const IDS: [&str; 4] = [
        "phalanx-v3",
        "phalanx-v2",
        "phalanx-custom:radius=5,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60",
        "phalanx-custom:radius=5,pieces=7,row=4,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,centre=2,points=5,rounds=60,support=same",
    ];

    proptest! {
        #[test]
        fn anything_that_parses_prints_back_byte_for_byte(
            v in (0u8..=10, 0u8..=20, 0u8..=10, 0u8..=10, 0u8..=9, 0u8..=21, 0u8..=4, 0u8..=5, 0u8..=5, 0u8..=21, 0u16..=260),
            first in 0u8..=3,
            zero in any::<bool>(),
            support in prop::sample::select(vec!["", ",support=same", ",support=front", ",support=x"]),
        ) {
            let (radius, pieces, row, attack, armor, health, breadth, depth, centre, points, rounds) = v;
            let pad = if zero { "0" } else { "" };
            let text = format!(
                "phalanx-custom:radius={pad}{radius},pieces={pieces},row={row},attack={attack},armor={armor},health={health},first={first},breadth={breadth},depth={depth},centre={centre},points={points},rounds={rounds}{support}"
            );
            if let Ok(r) = text.parse::<Ruleset>() {
                prop_assert_eq!(r.to_string(), text);
            }
        }

        #[test]
        fn arbitrary_text_never_panics(text in "\\PC{0,120}") {
            let _ = text.parse::<Ruleset>();
        }

        #[test]
        fn mutated_ids_never_panic(base in 0usize..4, at in any::<usize>(), byte in any::<u8>(), cut in any::<bool>()) {
            let mut bytes = IDS[base].as_bytes().to_vec();
            let at = at % bytes.len();
            if cut { bytes.remove(at); } else { bytes[at] = byte; }
            if let Ok(text) = String::from_utf8(bytes)
                && let Ok(r) = text.parse::<Ruleset>()
            {
                prop_assert_eq!(r.to_string(), text);
            }
        }
    }
}
