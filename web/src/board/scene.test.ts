import { describe, expect, it } from 'vitest';

import overEvents from '../../tests/fixtures/over.events';
import q39Actions from '../../tests/fixtures/q39.actions';
import q39Assign from '../../tests/fixtures/q39.assign';
import q39Played from '../../tests/fixtures/q39.played';
import q39Preview from '../../tests/fixtures/q39.preview';
import q39Reveal from '../../tests/fixtures/q39.reveal';
import q39View from '../../tests/fixtures/q39.view';
import type { LegalAction } from '../protocol/types';
import {
  arrow,
  badgeBox,
  center,
  chevronPoints,
  chipBox,
  hexPoints,
  kitePoints,
  link,
} from './geometry';
import { type Overlay, type SceneInput, scene } from './scene';

// Tiles of the worked example (spec 3.9) by name, and its pieces by id.
const [b3, c4, d4, e4, e5, f6, g5, g6, g7] = [
  center(-3, 2),
  center(-2, 1),
  center(-1, 1),
  center(0, 1),
  center(0, 0),
  center(1, -1),
  center(2, 0),
  center(2, -1),
  center(2, -2),
];
const G5 = 5;
const action = (n: string): LegalAction => {
  const found = q39Actions.find((a) => a.n === n);
  if (!found) throw new Error(n);
  return found;
};

type Move = Extract<Overlay, { kind: 'move' }>;

/** Athens' move window in the worked example, g5 selected and g5-g6:NW pending, with `change`. */
function moving(change: Partial<Move> = {}): SceneInput {
  const overlay: Move = {
    kind: 'move',
    selected: G5,
    actions: q39Actions,
    shown: action('g5-g6:NW'),
    lit: 'g5-g6:NW',
    preview: q39Preview,
    showCombat: true,
    ...change,
  };
  return { board: q39View, radius: 4, last: null, hot: 'A', overlay };
}

describe('the board as a drawing (W2)', () => {
  it('draws every tile, the centre and the pieces at rest', () => {
    const s = scene({
      board: q39View,
      radius: 4,
      last: null,
      hot: null,
      overlay: { kind: 'none' },
    });
    expect(s.viewBox).toBe('-275 -248 550.01 496');
    expect(s.tiles).toHaveLength(61);
    expect(s.tiles[30]).toEqual({ name: 'e5', points: hexPoints(e5), cls: 'tile centre' });
    expect(s.centreRing).toBe('24.25,-14 24.25,14 0,28 -24.25,14 -24.25,-14 0,-28');
    expect(s.glyphs.map((g) => [g.id, g.tile, g.cls])).toEqual(
      q39View.pieces.map((p) => [p.id, p.tile, '']),
    );
    expect(s.glyphs[3]).toEqual({
      id: 3,
      side: 'A',
      tile: 'd4',
      x: -29.44,
      y: 51,
      lunge: 'translate(0 0)',
      aim: 'rotate(270)',
      cls: '',
      clang: false,
    });
    // d4 faces N, so its health sits below it, at its back.
    expect(s.health[3]).toEqual({ id: 3, x: -29.44, y: 71.6, value: 3, pop: false });
    // c4, d4 and e4 stand in one wall, c6 and d6 in another.
    expect(s.links).toEqual([
      { ...link(c4, d4), foe: false },
      { ...link(d4, e4), foe: false },
      { ...link(center(-1, -1), center(-2, -1)), foe: true },
    ]);
    // b3 supports c4, f6 supports e5, and g7 supports f6.
    expect(s.supports).toEqual([
      { ...arrow(b3, c4, 0), foe: false },
      { ...arrow(f6, e5, 0), foe: true },
      { ...arrow(g7, f6, 0), foe: true },
    ]);
    // The chips of spec 3.9's bonuses, piece by piece.
    expect(s.chips.map((c) => [c.kind, c.text])).toEqual([
      ['armor', '1'],
      ['attack', '½'],
      ['armor', '2'],
      ['armor', '1'],
      ['attack', '2'],
      ['armor', '1'],
      ['armor', '1'],
      ['attack', '½'],
    ]);
    expect(s.chips[2]).toEqual({ ...chipBox(d4, 'armor', '2'), kind: 'armor', text: '2' });
    expect([s.strikes, s.badges, s.marks, s.rings, s.kites, s.crosses, s.sparks]).toEqual([
      [],
      [],
      [],
      [],
      [],
      [],
      [],
    ]);
    expect([s.path, s.ghost, s.animateIn, s.last]).toEqual([null, null, false, []]);
  });

  it('outlines the last move: both tiles of a step, one tile of a turn', () => {
    const at = (last: SceneInput['last']): readonly string[] =>
      scene({ board: q39View, radius: 4, last, hot: null, overlay: { kind: 'none' } }).last;
    expect(at({ from: 'g5', to: 'g6' })).toEqual([hexPoints(g5), hexPoints(g6)]);
    expect(at({ from: 'e6', to: 'e6' })).toEqual([hexPoints(center(0, -1))]);
  });

  it("shows a selected hoplite's legal tiles and every corner target (spec 9.4)", () => {
    const s = scene(moving({ shown: null, lit: null }));
    const cls = Object.fromEntries(
      s.tiles.filter((t) => t.cls !== 'tile').map((t) => [t.name, t.cls]),
    );
    expect(cls).toEqual({
      e5: 'tile centre',
      f5: 'tile legal hot',
      g5: 'tile sel',
      h5: 'tile legal hot',
      g6: 'tile legal hot',
      h6: 'tile legal hot',
    });
    expect(s.kites).toHaveLength(21);
    expect(s.kites[0]).toEqual({
      points: kitePoints(g5, 1),
      chevron: chevronPoints(g5, 1),
      on: false,
      action: 'g5:NE',
      tile: 'g5',
      facing: 1,
    });
    const faces = (tile: string): number[] =>
      s.kites.filter((k) => k.tile === tile).map((k) => k.facing);
    expect([faces('g5'), faces('h5'), faces('f5'), faces('g6'), faces('h6')]).toEqual([
      [1, 2, 3, 4, 5],
      [0, 1, 2, 3],
      [0, 3, 4, 5],
      [0, 1, 4, 5],
      [0, 1, 2, 5],
    ]);
    expect(s.glyphs.filter((g) => g.side === 'A').every((g) => g.cls === 'hot')).toBe(true);
    expect(s.glyphs.filter((g) => g.side === 'S').every((g) => g.cls === '')).toBe(true);
    expect([s.path, s.strikes]).toEqual([null, []]);
  });

  it('previews a pending move: ghost, faded origin, path, and the combat (spec 11.2)', () => {
    const s = scene(moving());
    expect(s.kites.filter((k) => k.on).map((k) => k.action)).toEqual(['g5-g6:NW']);
    expect(s.glyphs.filter((g) => g.id === G5).map((g) => [g.tile, g.aim, g.cls])).toEqual([
      ['g5', 'rotate(270)', 'faded hot'],
    ]);
    expect([s.ghost?.id, s.ghost?.tile, s.ghost?.aim, s.ghost?.cls]).toEqual([
      G5,
      'g6',
      'rotate(210)',
      'ghost hot',
    ]);
    expect(s.path).toEqual({ x1: 117.78, y1: 0, x2: 88.33, y2: -51 });
    // Facing NW on g6, its health sits at its back, down-right.
    expect(s.health.find((h) => h.id === G5)).toMatchObject({ x: 103.06, y: -38.9, value: 4 });
    // The badges of the spec 11.2 fixture, exactly.
    expect(s.badges).toEqual([
      { ...badgeBox(d4, '0'), text: '0', zero: true, range: false },
      { ...badgeBox(e4, '0–1'), text: '0–1', zero: false, range: true },
      { ...badgeBox(e5, '1'), text: '1', zero: false, range: false },
      { ...badgeBox(f6, '0–1'), text: '0–1', zero: false, range: true },
      { ...badgeBox(g6, '0'), text: '0', zero: true, range: false },
      { ...badgeBox(g7, '0'), text: '0', zero: true, range: false },
    ]);
    expect(s.badges[2]).toMatchObject({
      x: 10.2,
      y: -23.5,
      width: 16.6,
      textX: 18.5,
      textY: -12.2,
    });
    expect(s.badges[3]?.width).toBe(18.2);
    expect(s.marks).toEqual([
      [-16, -13],
      [n(g6[0] - 16), n(g6[1] - 13)],
    ]);
    expect(s.strikes).toEqual([
      { ...arrow(d4, e5, 4.5), cls: '' },
      { ...arrow(e4, e5, 4.5), cls: '' },
      { ...arrow(g7, g6, 4.5), cls: 'blocked' },
      { ...arrow(e5, e4, 4.5), cls: 'maybe' },
      { ...arrow(e5, d4, 4.5), cls: 'maybe' },
      { ...arrow(g6, f6, 0), cls: 'maybe' },
      { ...arrow(g6, g7, 4.5), cls: 'maybe' },
    ]);
    expect(s.strikes[1]).toMatchObject({ x1: 25.59, y1: 35.33, x2: 14.65, y2: 16.37 });
    // The links are those of the board after the move.
    expect(s.links).toHaveLength(3);
  });

  it('keeps the ghost, faded origin and path with the preview off, but no combat', () => {
    const s = scene(moving({ showCombat: false }));
    expect(s.glyphs.filter((g) => g.id === G5).map((g) => g.cls)).toEqual(['faded hot']);
    expect(s.ghost?.cls).toBe('ghost hot');
    expect(s.path).not.toBeNull();
    expect([s.strikes, s.badges, s.marks]).toEqual([[], [], []]);
  });

  it('names each tile no hoplite or ghost stands on, at its centre (spec 9.1)', () => {
    const rest = scene({
      board: q39View,
      radius: 4,
      last: null,
      hot: null,
      overlay: { kind: 'none' },
    });
    // Twelve hoplites stand on the 61 tiles; e5 holds Sparta's.
    expect(rest.names).toHaveLength(49);
    expect(rest.names[0]).toEqual({ name: 'a1', x: -117.78, y: 207 });
    expect(rest.names.map((t) => t.name)).not.toContain('e5');
    // A pending step hides the names under its faded origin and under its ghost.
    const pending = scene(moving()).names.map((t) => t.name);
    expect([pending.length, pending.includes('g5'), pending.includes('g6')]).toEqual([
      48,
      false,
      false,
    ]);
    // Gliding, the hoplite has left g5, and g5's name shows under it.
    const [played] = q39Played;
    const glide = scene({
      board: played.board,
      radius: 4,
      last: null,
      hot: null,
      overlay: { kind: 'glide', piece: G5, from: { tile: 'g5', facing: 0 }, k: 0.5 },
    }).names.map((t) => t.name);
    expect([glide.length, glide.includes('g5'), glide.includes('g6')]).toEqual([49, true, false]);
  });

  it('turns a hoplite in place with a ghost on its own tile and no path', () => {
    const s = scene(moving({ shown: action('g5:NE'), lit: 'g5:NE', preview: null }));
    expect(s.glyphs.filter((g) => g.id === G5)).toEqual([]);
    expect([s.ghost?.tile, s.ghost?.aim, s.ghost?.cls]).toEqual(['g5', 'rotate(330)', 'ghost hot']);
    expect([s.path, s.strikes]).toEqual([null, []]);
  });

  it('glides the moved hoplite from where it stood, with its health beside it (spec 9.6)', () => {
    const [played] = q39Played;
    const glide = (k: number) =>
      scene({
        board: played.board,
        radius: 4,
        last: null,
        hot: null,
        overlay: { kind: 'glide', piece: G5, from: { tile: 'g5', facing: 0 }, k },
      });
    const half = glide(0.5);
    expect(half.glyphs.find((g) => g.id === G5)).toMatchObject({
      tile: 'g6',
      x: 103.06,
      y: -25.5,
      aim: 'rotate(240)',
    });
    // Its health turns with it, staying at its back.
    expect(half.health.find((h) => h.id === G5)).toMatchObject({ x: 111.56, y: -7.18, value: 4 });
    expect(glide(1).glyphs.find((g) => g.id === G5)).toMatchObject({
      x: 88.33,
      y: -51,
      aim: 'rotate(210)',
    });
    expect(half.glyphs.find((g) => g.id === 3)?.x).toBe(-29.44);
  });

  it("joins the mover's wall links, supports and chips only when it arrives", () => {
    // c2 side-steps to b2, beside a2 and facing the same way, in front of a1, which supports it.
    const board = {
      pieces: [
        { id: 0, side: 'A', tile: 'a1', facing: 0, health: 4, breadth: 0, attack: 0 },
        { id: 1, side: 'A', tile: 'a2', facing: 0, health: 4, breadth: 1, attack: 1 },
        { id: 2, side: 'A', tile: 'b2', facing: 0, health: 4, breadth: 1, attack: 1 },
      ],
      walls: [[1, 2]],
      supports: [
        [0, 1],
        [0, 2],
      ],
    } as const;
    const at = (k: number) =>
      scene({
        board,
        radius: 4,
        last: null,
        hot: null,
        overlay: { kind: 'glide', piece: 2, from: { tile: 'c2', facing: 0 }, k },
      });
    const [a1, a2, b2] = [center(-4, 4), center(-4, 3), center(-3, 3)];
    const midway = at(0.99);
    expect([midway.links, midway.supports]).toEqual([[], [{ ...arrow(a1, a2, 0), foe: false }]]);
    expect(midway.chips.map((c) => [c.x, c.kind])).toEqual([
      [chipBox(a2, 'armor', '1').x, 'armor'],
      [chipBox(a2, 'attack', '½').x, 'attack'],
    ]);
    const arrived = at(1);
    expect(arrived.links).toEqual([{ ...link(a2, b2), foe: false }]);
    expect(arrived.supports).toEqual([
      { ...arrow(a1, a2, 0), foe: false },
      { ...arrow(a1, b2, 0), foe: false },
    ]);
    expect(arrived.chips).toHaveLength(4);
  });

  it('shows the assignment: ? until picked, rings on the selected striker, chosen strikes (spec 9.5)', () => {
    const combat = q39Assign.stage.combat;
    const assign = (picks: [number, number][], selected: number | null) =>
      scene({
        board: combat,
        radius: 4,
        last: q39Assign.last,
        hot: 'all',
        overlay: { kind: 'assign', combat, picks: new Map(picks), selected },
      });
    const choosing = assign([], G5);
    expect(choosing.marks).toEqual([
      [-16, -13],
      [n(g6[0] - 16), n(g6[1] - 13)],
    ]);
    expect(choosing.rings).toEqual([f6, g7].map(([x, y]) => [n(x), n(y)]));
    expect(choosing.strikes).toEqual([
      { ...arrow(g6, f6, 0), cls: 'maybe' },
      { ...arrow(g6, g7, 0), cls: 'maybe' },
    ]);
    expect(choosing.tiles.find((t) => t.name === 'g6')?.cls).toBe('tile sel');
    expect(choosing.glyphs.every((g) => g.cls === 'hot')).toBe(true);
    expect(choosing.badges).toEqual([]);
    // g6 picks f6; e5 is selected next, and it picks e4 in turn: striking from the centre, it can hurt e4.
    const picked = assign(
      [
        [G5, 9],
        [6, 4],
      ],
      null,
    );
    expect([picked.marks, picked.rings]).toEqual([[], []]);
    expect(picked.strikes).toEqual([
      { ...arrow(e5, e4, 0), cls: '' },
      { ...arrow(g6, f6, 0), cls: '' },
    ]);
  });

  it('names the side making the move or the picks, whose colours they take', () => {
    const combat = q39Assign.stage.combat;
    const picking = (selected: number | null) =>
      scene({
        board: combat,
        radius: 4,
        last: null,
        hot: 'all',
        overlay: { kind: 'assign', combat, picks: new Map(), selected },
      }).acting;
    // A move window is the side to move's; picks are the selected striker's side's: g6 Athens', e5 Sparta's.
    expect([scene(moving()).acting, scene({ ...moving(), hot: 'S' }).acting]).toEqual(['A', 'S']);
    expect([picking(G5), picking(6), picking(null)]).toEqual(['A', 'S', null]);
    // Nobody is choosing while a position is only shown, or a turn plays out.
    const shown = (overlay: Overlay) =>
      scene({ board: combat, radius: 4, last: null, hot: null, overlay }).acting;
    expect([shown({ kind: 'none' }), shown({ kind: 'reveal', strikes: [], hits: [] })]).toEqual([
      null,
      null,
    ]);
  });

  it('reveals every strike and each hit, then jabs, lands and knocks health down (spec 9.6)', () => {
    const [revealed] = q39Reveal;
    const before = q39Assign.stage.combat;
    const base = { board: before, radius: 4, last: null, hot: null } as const;
    const { strikes, hits } = revealed;
    const reveal = scene({ ...base, overlay: { kind: 'reveal', strikes, hits } });
    expect(reveal.animateIn).toBe(true);
    // Grey where the hoplite struck takes nothing: g6. e5, striking from the centre, gets through e4.
    expect(reveal.strikes.map((a) => a.cls)).toEqual(['', '', '', '', 'blocked']);
    expect(reveal.strikes[2]).toEqual({ ...arrow(e5, e4, 4.5), cls: '' });
    // One badge per struck piece, in the order of its hits: e4, e5, f6, g6.
    expect(reveal.badges).toEqual([
      { ...badgeBox(e4, '1'), text: '1', zero: false, range: false },
      { ...badgeBox(e5, '1'), text: '1', zero: false, range: false },
      { ...badgeBox(f6, '1'), text: '1', zero: false, range: false },
      { ...badgeBox(g6, '0'), text: '0', zero: true, range: false },
    ]);
    const damage = (t: number, reduced = false) =>
      scene({
        ...base,
        overlay: { kind: 'damage', strikes, hits, t, after: revealed.board, reduced },
      });
    const hit = damage(140);
    expect(hit.animateIn).toBe(false);
    const d4Glyph = hit.glyphs.find((g) => g.id === 3);
    expect([d4Glyph?.lunge, d4Glyph?.aim]).toEqual(['translate(4.5 -7.79)', 'rotate(300)']);
    // e4 and f6 took 1, and e5 took 1 and lives on 1; g6 takes nothing, and clangs.
    expect(hit.health.filter((h) => h.pop).map((h) => [h.id, h.value])).toEqual([
      [4, 3],
      [6, 1],
      [9, 3],
    ]);
    expect(hit.glyphs.filter((g) => g.clang).map((g) => g.id)).toEqual([5]);
    expect(hit.sparks).toHaveLength(5);
    expect(hit.sparks.map((sp) => sp.blocked)).toEqual([false, false, false, false, true]);
    const early = damage(139);
    expect([
      early.health.some((h) => h.pop),
      early.glyphs.some((g) => g.clang),
      early.sparks,
    ]).toEqual([false, false, []]);
    expect(early.health.find((h) => h.id === 6)?.value).toBe(2);
    // With reduced motion nothing moves: health drops at the start of the phase.
    const still = damage(0, true);
    expect(still.glyphs.every((g) => g.lunge === 'translate(0 0)')).toBe(true);
    expect(still.health.find((h) => h.id === 6)).toMatchObject({ value: 1, pop: true });
    expect([still.sparks, still.glyphs.some((g) => g.clang)]).toEqual([[], false]);
  });

  it('fades the fallen and crosses them out, on the board before they are removed', () => {
    // A lone rear strike does 2: the last 2 health of the Spartan on e5 (1).
    const [played, revealed] = overEvents;
    const s = scene({
      board: played.board,
      radius: 4,
      last: null,
      hot: null,
      overlay: { kind: 'fallen', removed: revealed.removed, after: revealed.board },
    });
    expect(s.glyphs.filter((g) => g.cls === 'dying').map((g) => g.id)).toEqual([1]);
    expect(s.health.find((h) => h.id === 1)?.value).toBe(0);
    expect(s.health.find((h) => h.id === 0)?.value).toBe(4);
    expect(s.crosses).toEqual([
      { x1: -9, y1: -9, x2: 9, y2: 9 },
      { x1: 9, y1: -9, x2: -9, y2: 9 },
    ]);
    expect([s.strikes, s.badges]).toEqual([[], []]);
  });
});

function n(v: number): number {
  return Math.round(v * 100) / 100;
}
