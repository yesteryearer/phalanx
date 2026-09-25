//! Combat (spec 3.3, 3.7): who strikes whom, where each strike lands, and how hard.

use crate::hex::Group;

/// The damage of one strike (spec 3.3): attack plus any wall bonus, minus the armor that counts for
/// the group struck. Only the front can stop a strike completely; sides and rear always take 1.
#[cfg_attr(not(test), expect(dead_code, reason = "combat uses it from slice S12 on"))]
pub(crate) fn damage(attack: u8, wall: u8, armor: u8, group: Group) -> u8 {
    let (armor, floor) = match group {
        Group::Front => (i16::from(armor) + 1, 0),
        Group::Side => (i16::from(armor), 1),
        Group::Rear => (i16::from(armor.saturating_sub(1)), 1),
    };
    let raw = i16::from(attack) + i16::from(wall) - armor;
    u8::try_from(raw.max(floor)).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod damage_tests {
    use super::*;
    use crate::hex::Group::{Front, Rear, Side};

    #[test]
    fn the_v1_table() {
        let table: Vec<[u8; 2]> =
            [Front, Side, Rear].iter().map(|&g| [damage(3, 0, 2, g), damage(3, 1, 2, g)]).collect();
        assert_eq!(table, [[0, 1], [1, 2], [2, 3]]);
    }

    #[test]
    fn edge_values() {
        assert_eq!(
            [damage(1, 0, 8, Front), damage(1, 0, 8, Side), damage(1, 0, 8, Rear)],
            [0, 1, 1]
        );
        assert_eq!(damage(3, 0, 0, Rear), 3, "rear armor never goes below 0");
        assert_eq!(damage(9, 3, 0, Rear), 12, "the largest strike the ruleset bounds allow");
    }

    #[test]
    fn laws_over_the_validated_ranges() {
        for attack in 1..=9 {
            for wall in 0..=3 {
                for armor in 0..=8 {
                    let [f, s, r] = [Front, Side, Rear].map(|g| damage(attack, wall, armor, g));
                    assert!(s >= 1 && r >= 1, "sides and rear always take 1");
                    assert!(
                        f <= s && s <= r,
                        "the further round, the harder: {attack} {wall} {armor}"
                    );
                    assert!(r <= 12);
                }
            }
        }
    }
}
