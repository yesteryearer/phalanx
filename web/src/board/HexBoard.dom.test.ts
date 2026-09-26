import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';

import q39Actions from '../../tests/fixtures/q39.actions';
import q39Assign from '../../tests/fixtures/q39.assign';
import q39Preview from '../../tests/fixtures/q39.preview';
import q39Reveal from '../../tests/fixtures/q39.reveal';
import q39View from '../../tests/fixtures/q39.view';
import type { Board } from '../protocol/types';
import HexBoard from './HexBoard.vue';
import { type Overlay, type Scene, scene } from './scene';
import type { Tap } from './tap';

const G5 = 5;
const pendingMove: Overlay = {
  kind: 'move',
  selected: G5,
  actions: q39Actions,
  shown: q39Actions.find((a) => a.n === 'g5-g6:NW') ?? null,
  lit: 'g5-g6:NW',
  preview: q39Preview,
  showCombat: true,
};

const drawn = (overlay: Overlay, board: Board = q39View): Scene =>
  scene({ board, radius: 4, last: { from: 'f3', to: 'f3' }, hot: 'A', overlay });

const render = (s: Scene) => mount(HexBoard, { props: { scene: s, label: 'The board' } });

describe('the board component (W11)', () => {
  it('draws the 61 tiles, the centre with its ring, and the frame', () => {
    const svg = render(drawn({ kind: 'none' })).find('svg');
    expect(svg.attributes('viewBox')).toBe('-275 -248 550.01 496');
    expect(svg.attributes('aria-label')).toBe('The board');
    expect(svg.findAll('polygon.tile')).toHaveLength(61);
    expect(svg.find('polygon.tile.centre').attributes('data-tile')).toBe('e5');
    expect(svg.find('polygon.centre-ring').attributes('points')).toBe(
      '24.25,-14 24.25,14 0,28 -24.25,14 -24.25,-14 0,-28',
    );
    expect(svg.findAll('polygon.last')).toHaveLength(1);
  });

  it('names each empty tile at its centre (spec 9.1)', () => {
    const names = render(drawn({ kind: 'none' })).findAll('text.tname');
    expect(names).toHaveLength(49);
    expect([names[0]?.text(), names[0]?.attributes('x'), names[0]?.attributes('y')]).toEqual([
      'a1',
      '-117.78',
      '207',
    ]);
  });

  it("takes Sparta's colours while Sparta moves or picks", () => {
    const athens = drawn(pendingMove);
    const classes = (s: Scene) => render(s).find('svg').classes();
    expect([classes(athens), classes({ ...athens, acting: 'S' })]).toEqual([[], ['acting-sparta']]);
  });

  it('builds each hoplite as the prototype does', () => {
    const glyphs = render(drawn({ kind: 'none' })).findAll('g.glyph');
    expect(glyphs).toHaveLength(12);
    const d4 = glyphs[3];
    expect(d4?.classes()).toEqual(['glyph', 'g-you', 'hot']);
    expect(d4?.attributes()).toMatchObject({
      transform: 'translate(-29.44 51)',
      'data-piece': '3',
    });
    const lunge = d4?.find(':scope > g.lunge');
    const aim = lunge?.find(':scope > g.aim');
    expect(lunge?.attributes('transform')).toBe('translate(0 0)');
    expect(aim?.attributes('transform')).toBe('rotate(270)');
    expect(
      aim?.findAll(':scope > *').map((e) => [e.element.tagName, e.classes()[0], e.attributes('r')]),
    ).toEqual([
      ['path', 'wedge', undefined],
      ['circle', 'shield', '12.5'],
      ['circle', 'rim', '8.3'],
    ]);
    expect(aim?.find('path.wedge').attributes('d')).toBe('M 23 0 L 8.04 6.75 L 8.04 -6.75 Z');
    expect(lunge?.find(':scope > text.mark').text()).toBe('α');
    expect(glyphs[6]?.find('text.mark').text()).toBe('Λ');
    expect(glyphs[6]?.classes()).toEqual(['glyph', 'g-foe']);
  });

  it('draws the layers in the prototype order, supports under the pieces, and every label above every line', () => {
    const svg = render(drawn(pendingMove)).find('svg');
    const layers = svg.findAll(':scope > *').map((e) => e.classes()[0] ?? e.element.tagName);
    const order = layers.filter((c, i) => c !== layers[i - 1]);
    expect(order).toEqual([
      'tile',
      'centre-ring',
      'last',
      'tname',
      'link',
      'support',
      'glyph',
      'path',
      'glyph',
      'strike',
      'qmark',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'kite',
      'chev',
      'bonus',
      'hp',
      'badge',
    ]);
    const ghost = svg.find('g.glyph.ghost');
    expect(ghost.attributes()).toMatchObject({ 'data-kind': 'ghost', 'data-tile': 'g6' });
    expect(ghost.attributes('data-piece')).toBeUndefined();
    expect(svg.find('polygon.kite.on').attributes()).toMatchObject({
      'data-action': 'g5-g6:NW',
      'data-tile': 'g6',
      'data-facing': '5',
    });
    expect(svg.findAll('g.badge.zero')).toHaveLength(3);
    expect(svg.findAll('g.badge.range')).toHaveLength(2);
    expect(svg.findAll('g.strike.maybe')).toHaveLength(4);
    expect(svg.findAll('g.strike.blocked')).toHaveLength(1);
    // The board after the move: b3 supports c4, f6 supports e5 and g7 supports f6; five armor chips
    // (c4, d4, e4, c6, d6) and three attack chips (c4, e5, f6).
    expect([svg.findAll('g.support'), svg.findAll('g.support.foe')].map((g) => g.length)).toEqual([
      3, 2,
    ]);
    expect(
      [svg.findAll('g.bonus.armor'), svg.findAll('g.bonus.attack')].map((g) => g.length),
    ).toEqual([5, 3]);
    expect(svg.find('g.bonus.attack text').text()).toBe('½');
  });

  it("places health at each hoplite's back, opposite its spear (spec 9.1)", () => {
    const facing = (f: 0 | 2) =>
      render(
        drawn(
          { kind: 'none' },
          {
            pieces: [{ id: 0, side: 'A', tile: 'e5', facing: f, health: 4, breadth: 0, attack: 0 }],
            walls: [],
            supports: [],
          },
        ),
      )
        .find('text.hp')
        .attributes();
    expect(facing(0)).toMatchObject({ x: '0', y: '20.6' });
    expect(facing(2)).toMatchObject({ x: '-14.72', y: '-4.9' });
  });

  it('lands the jab at 140 ms: spears out, health down with a pop, shields clanging', () => {
    const [revealed] = q39Reveal;
    const svg = render(
      scene({
        board: q39Assign.stage.combat,
        radius: 4,
        last: null,
        hot: null,
        overlay: {
          kind: 'damage',
          strikes: revealed.strikes,
          hits: revealed.hits,
          t: 140,
          after: revealed.board,
          reduced: false,
        },
      }),
    ).find('svg');
    const d4 = svg.find('g.glyph[data-piece="3"]');
    expect(d4.find('g.lunge').attributes('transform')).toBe('translate(4.5 -7.79)');
    expect(d4.find('g.aim').attributes('transform')).toBe('rotate(300)');
    expect(svg.find('text.hp[data-hp="6"]').classes()).toEqual(['hp', 'pop']);
    expect(svg.find('text.hp[data-hp="6"]').text()).toBe('1');
    expect(svg.find('text.hp[data-hp="4"]').text()).toBe('3');
    expect(svg.find('text.hp[data-hp="9"]').text()).toBe('3');
    expect(
      svg
        .findAll('circle.shield.clang')
        .map((c) => c.element.closest('[data-piece]')?.getAttribute('data-piece')),
    ).toEqual(['5']);
    expect(svg.findAll('g.spark')).toHaveLength(5);
    expect(svg.findAll('g.spark.blocked')).toHaveLength(1);
  });

  it('says what a tap landed on', async () => {
    const board = render(drawn(pendingMove));
    const taps = (): Tap[] => (board.emitted('tap') ?? []).map(([tap]) => tap as Tap);
    await board.find('polygon.kite[data-action="g5-h6:N"]').trigger('click');
    await board.find('g.glyph[data-piece="3"] circle.shield').trigger('click');
    await board.find('g.glyph.ghost circle.shield').trigger('click');
    await board.find('polygon.tile[data-tile="a1"]').trigger('click');
    await board.find('svg').trigger('click');
    expect(taps()).toEqual([
      { kind: 'kite', action: 'g5-h6:N' },
      { kind: 'piece', piece: 3 },
      { kind: 'ghost' },
      { kind: 'tile', tile: 'a1' },
      { kind: 'empty' },
    ]);
  });

  it('previews a corner target under the mouse, but not under a finger', async () => {
    const board = render(drawn(pendingMove));
    const kite = board.find('polygon.kite[data-action="g5-h6:N"]');
    await kite.trigger('pointermove', { pointerType: 'touch' });
    await kite.trigger('pointermove', { pointerType: 'mouse' });
    await kite.trigger('pointermove', { pointerType: 'mouse' });
    await board
      .find('polygon.tile[data-tile="a1"]')
      .trigger('pointermove', { pointerType: 'mouse' });
    await kite.trigger('pointermove', { pointerType: 'mouse' });
    await board.find('svg').trigger('pointerleave');
    expect(board.emitted('hover')).toEqual([['g5-h6:N'], [null], ['g5-h6:N'], [null]]);
  });
});
