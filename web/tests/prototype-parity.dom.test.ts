// The board draws what the prototype the owner chose draws (design-m2-m3 section 4.3). jsdom runs the
// prototype's own scripts; both boards are compared layer by layer, as sets of shapes: tag, classes,
// geometry and text, with data-* attributes ignored, since the two tag their shapes differently. The
// prototype computes v1's combat itself, so only the layers rules v2 left alone are compared: the
// tiles, the pieces, the move and its corner targets, and the choosers' marks and target rings. The
// scene's and the board's own tests pin the rest.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { mount } from '@vue/test-utils';
import { JSDOM } from 'jsdom';
import { describe, expect, it } from 'vitest';

import HexBoard from '../src/board/HexBoard.vue';
import { type Overlay, scene } from '../src/board/scene';
import type { Board } from '../src/protocol/types';
import q39Actions from './fixtures/q39.actions';
import q39Assign from './fixtures/q39.assign';
import q39Preview from './fixtures/q39.preview';
import q39Reveal from './fixtures/q39.reveal';
import q39View from './fixtures/q39.view';

const GEOMETRY = [
  'points',
  'x',
  'y',
  'x1',
  'y1',
  'x2',
  'y2',
  'cx',
  'cy',
  'r',
  'd',
  'transform',
  'width',
  'height',
  'rx',
  'opacity',
];

interface Shape {
  readonly tag: string;
  readonly cls: readonly string[];
  readonly geometry: readonly (readonly [string, string])[];
  readonly text: string;
  readonly kids: readonly Shape[];
}

function shape(el: Element): Shape {
  return {
    tag: el.tagName.toLowerCase(),
    cls: [...el.classList].sort(),
    geometry: GEOMETRY.flatMap((a) => {
      const v = el.getAttribute(a);
      return v === null ? [] : [[a, v] as const];
    }),
    text: el.tagName.toLowerCase() === 'text' ? el.textContent.trim() : '',
    kids: [...el.children].map(shape),
  };
}

/** The layers rules v2 did not change. */
const SAME = new Set([
  'tile',
  'centre-ring',
  'last',
  'glyph',
  'path',
  'qmark',
  'target-ring',
  'kite',
  'chev',
]);

/** Each layer of a board's SVG that rules v2 left alone, named by its shapes' first class, as a sorted
 * list of shapes. */
function layers(svg: Element): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  for (const el of svg.children) {
    const layer = el.classList.item(0) ?? el.tagName.toLowerCase();
    if (SAME.has(layer)) (out[layer] ??= []).push(JSON.stringify(shape(el)));
  }
  for (const list of Object.values(out)) list.sort();
  return out;
}

/** The prototype, running, with its timers and animation frames stopped so that only its buttons advance it. */
function prototype() {
  // A path, not new URL(…, import.meta.url): Vite rewrites that pattern into a dev-server address here.
  const page = join(import.meta.dirname, '../../spec/explorations/q28-move-input.html');
  const html = readFileSync(page, 'utf8');
  const dom = new JSDOM(html, {
    runScripts: 'dangerously',
    beforeParse(window) {
      window.setTimeout = (() => 0) as unknown as typeof window.setTimeout;
      window.requestAnimationFrame = () => 0;
    },
  });
  const doc = dom.window.document;
  const click = (selector: string): void => {
    const el = doc.querySelector(selector);
    if (!el) throw new Error(`the prototype has no ${selector}`);
    el.dispatchEvent(new dom.window.MouseEvent('click', { bubbles: true }));
  };
  const scheme = doc.querySelector<HTMLInputElement>('#scheme-b');
  if (!scheme) throw new Error('no scheme B');
  scheme.checked = true;
  scheme.dispatchEvent(new dom.window.Event('change'));
  const board = (): Element => {
    const svg = doc.querySelector('#board svg');
    if (!svg) throw new Error('the prototype drew no board');
    return svg;
  };
  return { click, board };
}

/** Our board for `overlay`, drawn on `board`, with pieces of `hot` taking taps. */
function ours(overlay: Overlay, board: Board = q39View, hot: 'A' | 'all' | null = 'A'): Element {
  const s = scene({ board, radius: 4, last: null, hot, overlay });
  return mount(HexBoard, { props: { scene: s, label: '' } }).find('svg').element;
}

// The prototype predates side steps (spec v1.2): its g5 steps only to g6 and h6. Our board is given the
// same subset, so the comparison is of the drawing alone; the scene's own tests pin all 21 targets.
const forward = q39Actions.filter((a) => a.piece === 5 && ['g5', 'g6', 'h6'].includes(a.to));

describe('the board draws what the prototype draws (design-m2-m3 section 4.3)', () => {
  it('in a move window, with g5 selected and g5-g6:NW pending under the preview', () => {
    const p = prototype();
    expect(Object.keys(layers(p.board()))).toContain('tile');
    p.click('.glyph[data-id="a5"] .shield');
    p.click('.kite[data-q="2"][data-r="-1"][data-f="5"]');
    const shown = forward.find((a) => a.n === 'g5-g6:NW') ?? null;
    const overlay: Overlay = {
      kind: 'move',
      selected: 5,
      actions: forward,
      shown,
      lit: 'g5-g6:NW',
      preview: q39Preview,
      showCombat: true,
    };
    expect(layers(ours(overlay))).toEqual(layers(p.board()));
  });

  it('while Athens assigns, before and after picking a target for g6', () => {
    const p = prototype();
    p.click('.glyph[data-id="a5"] .shield');
    p.click('.kite[data-q="2"][data-r="-1"][data-f="5"]');
    p.click('#btn-end');
    const combat = q39Assign.stage.combat;
    const assign = (picks: [number, number][], selected: number | null): Overlay => ({
      kind: 'assign',
      combat,
      picks: new Map(picks),
      selected,
    });
    expect(layers(ours(assign([], 5), combat, 'all'))).toEqual(layers(p.board()));
    p.click('.glyph[data-id="s3"] .shield');
    expect(layers(ours(assign([[5, 9]], null), combat, 'all'))).toEqual(layers(p.board()));
  });

  it('when the strikes are revealed', () => {
    // Under v1 the prototype then fells e5; under v2 it takes 1 and lives, so the Fallen differs.
    const p = prototype();
    p.click('.glyph[data-id="a5"] .shield');
    p.click('.kite[data-q="2"][data-r="-1"][data-f="5"]');
    p.click('#btn-end');
    p.click('.glyph[data-id="s3"] .shield');
    p.click('#btn-lock');
    const [revealed] = q39Reveal;
    const before = q39Assign.stage.combat;
    const reveal: Overlay = { kind: 'reveal', strikes: revealed.strikes, hits: revealed.hits };
    expect(layers(ours(reveal, before, null))).toEqual(layers(p.board()));
  });
});
