//! Laws every ply obeys, whatever its source: the reference games or random play.

use phalanx_core::{Dir, Ruleset, Side, State, Strike, Support, Sym, Symmetric, WallLink};

use crate::support::rng::Ply;

/// Every step of the ply commutes with all twelve symmetries (spec 3.10, 11.2): the action and its
/// preview, the strikers, the strike between every pair of neighbours, the wall links and supports,
/// and the resolution with the same picks.
pub fn assert_equivariant(rules: &Ruleset, ply: &Ply, at: &str) {
    let board = rules.board();
    let preview = rules.preview(&ply.before, ply.action);
    let strikers = rules.strikers(&ply.combat);
    let walls = |s: &State, g: Sym| {
        let mut links: Vec<WallLink> = rules.walls(s).map(|w| w.map(g, board)).collect();
        links.sort_unstable_by_key(|w| (w.left, w.right));
        links
    };
    let supports = |s: &State, g: Sym| {
        let mut links: Vec<Support> = rules.supports(s).map(|u| u.map(g, board)).collect();
        links.sort_unstable_by_key(|u| (u.supporter, u.supported));
        links
    };
    let pieces = || ply.combat.pieces(Side::Athens).iter().chain(ply.combat.pieces(Side::Sparta));
    for g in Sym::ALL {
        let (before, action) = (ply.before.map(g, board), ply.action.map(g, board));
        let combat = ply.combat.map(g, board);
        assert_eq!(rules.apply_action(&before, action), Ok(combat), "{at}, {g:?}: apply");
        assert_eq!(
            rules.preview(&before, action),
            preview.map(|p| p.map(g, board)),
            "{at}, {g:?}: preview"
        );
        assert_eq!(rules.strikers(&combat), strikers.map(g, board), "{at}, {g:?}: strikers");
        for p in pieces() {
            for t in Dir::ALL.into_iter().filter_map(|d| board.neighbour(p.tile, d)) {
                assert_eq!(
                    rules.strike(&combat, p.tile.map(g, board), t.map(g, board)),
                    rules.strike(&ply.combat, p.tile, t).map(|x| x.map(g, board)),
                    "{at}, {g:?}: strike"
                );
            }
        }
        assert_eq!(walls(&combat, Sym::IDENTITY), walls(&ply.combat, g), "{at}, {g:?}: walls");
        assert_eq!(
            supports(&combat, Sym::IDENTITY),
            supports(&ply.combat, g),
            "{at}, {g:?}: supports"
        );
        let [athens, sparta] = ply.picks.map(|a| a.map(g, board));
        assert_eq!(
            rules.resolve_combat(&combat, &athens, &sparta),
            Ok((ply.after.map(g, board), ply.report.map(g, board))),
            "{at}, {g:?}: resolve"
        );
    }
}

/// The preview foretells the combat (spec 6.3): its certain strikes all land, every strike that lands
/// was foreseen, and each defender's hit lies within its range.
pub fn assert_preview_foretells(rules: &Ruleset, ply: &Ply, at: &str) {
    let preview =
        rules.preview(&ply.before, ply.action).unwrap_or_else(|e| panic!("{at}: preview {e:?}"));
    let strikes = ply.report.strikes();
    let foreseen = |x: &Strike| {
        preview.certain().contains(x)
            || preview.possible().iter().any(|p| p.left == *x || p.right == *x)
    };
    assert!(preview.certain().iter().all(|x| strikes.contains(x)), "{at}: a certain strike missed");
    assert!(strikes.iter().all(foreseen), "{at}: a strike was not foreseen");
    for r in preview.ranges() {
        let dealt =
            ply.report.hits().iter().find(|h| h.defender == r.defender).map_or(0, |h| h.damage);
        assert!((r.min..=r.max).contains(&dealt), "{at}: {r:?}, but {dealt} dealt");
    }
    for h in ply.report.hits() {
        assert!(
            preview.ranges().iter().any(|r| r.defender == h.defender),
            "{at}: {h:?} unforeseen"
        );
    }
}
