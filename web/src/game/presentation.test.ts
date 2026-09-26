import { describe, expect, it } from 'vitest';

import overEvents from '../../tests/fixtures/over.events';
import q39Played from '../../tests/fixtures/q39.played';
import q39Reveal from '../../tests/fixtures/q39.reveal';
import q39View from '../../tests/fixtures/q39.view';
import quietEvents from '../../tests/fixtures/quiet.events';
import startView from '../../tests/fixtures/start.view';
import type { AuthorityEvent, View } from '../protocol/types';
import { type Shown, type Speed, presenter } from './presentation';

const viewed = (view: View): AuthorityEvent => ({ type: 'view', view });
const [played, presentingAfterMove] = q39Played;
const [revealed, presentingAfterReveal] = q39Reveal;

/** A presenter on a fake clock: `at(t)` moves time to t and runs the frames asked for so far. */
function harness(speed: Speed = 'normal', reduced = false) {
  let now = 0;
  let frames: (() => void)[] = [];
  let shown: Shown | null = null;
  const log: string[] = [];
  const p = presenter(
    { now: () => now, frame: (run) => frames.push(run) },
    () => ({ speed, reduced }),
    {
      change: (s) => (shown = s),
      done: () => log.push(`done at ${now}`),
      over: (result, reason) => log.push(`${result} by ${reason} at ${now}`),
    },
  );
  const at = (t: number): Shown => {
    now = t;
    const run = frames;
    frames = [];
    for (const f of run) f();
    if (!shown) throw new Error('nothing shown');
    return shown;
  };
  return { p, at, log, waiting: () => frames.length };
}

describe('the presentation queue (W6, spec 9.6)', () => {
  it('plays the move, the reveal and the damage in turn, then says it is done', () => {
    // In the worked example nobody falls (spec 3.9: e5 takes 1 and lives), so the Fallen is skipped.
    const h = harness();
    h.p.push([viewed(q39View), played, revealed, presentingAfterReveal]);
    expect(h.at(0)).toMatchObject({ phase: 'move', view: q39View });
    expect(h.at(249).phase).toBe('move');
    expect(h.at(250).phase).toBe('reveal');
    expect(h.at(1549).phase).toBe('reveal');
    expect(h.at(1550).phase).toBe('damage');
    expect(h.at(3049).view).toBe(q39View);
    expect(h.log).toEqual([]);
    const end = h.at(3050);
    expect([end.phase, end.view, end.frame, [...end.skipped]]).toEqual([
      'next',
      presentingAfterReveal.view,
      null,
      ['assign', 'fallen'],
    ]);
    expect([h.log, h.waiting()]).toEqual([['done at 3050'], 0]);
  });

  it('keeps every step to its time however late a frame comes', () => {
    const h = harness();
    h.p.push([viewed(q39View), played, revealed, presentingAfterReveal]);
    expect(h.at(1000).phase).toBe('reveal');
    expect(h.at(1550).phase).toBe('damage');
    expect(h.at(5000).phase).toBe('next');
    expect(h.log).toEqual(['done at 5000']);
  });

  it('draws each step: the glide, the reveal, the jab in Normal time, and the fallen', () => {
    const h = harness();
    h.p.push([viewed(q39View), played, revealed, presentingAfterReveal]);
    expect(h.at(125).frame).toEqual({
      board: played.board,
      overlay: { kind: 'glide', piece: 5, from: { tile: 'g5', facing: 0 }, k: 0.5 },
    });
    expect(h.at(300).frame).toEqual({
      board: played.board,
      overlay: { kind: 'reveal', strikes: revealed.strikes, hits: revealed.hits },
    });
    expect(h.at(1690).frame).toEqual({
      board: played.board,
      overlay: {
        kind: 'damage',
        strikes: revealed.strikes,
        hits: revealed.hits,
        t: 140,
        after: revealed.board,
        reduced: false,
      },
    });
    expect(h.at(3100).frame).toBeNull();
  });

  it('outlines the move being played from its first frame', () => {
    const h = harness();
    h.p.push([viewed(startView)]);
    expect(h.at(0).last).toBeNull();
    h.p.push([viewed(q39View), played]);
    expect(h.at(10).last).toEqual({ from: 'g5', to: 'g6' });
    h.p.push([presentingAfterMove]);
    expect(h.at(250).last).toEqual({ from: 'g5', to: 'g6' });
  });

  it('halves every duration when Fast, the jab included', () => {
    const h = harness('fast');
    h.p.push([viewed(q39View), played, revealed, presentingAfterReveal]);
    expect(h.at(124).phase).toBe('move');
    expect(h.at(125).phase).toBe('reveal');
    expect(h.at(845).frame?.overlay).toMatchObject({ kind: 'damage', t: 140 });
    h.at(1524);
    expect(h.log).toEqual([]);
    h.at(1525);
    expect(h.log).toEqual(['done at 1525']);
  });

  it('changes everything at once when Off', () => {
    const h = harness('off');
    h.p.push([viewed(q39View), played, revealed, presentingAfterReveal]);
    expect([h.log, h.waiting()]).toEqual([['done at 0'], 0]);
    expect(h.at(0).frame).toBeNull();
  });

  it('with reduced motion keeps the durations but moves nothing', () => {
    const h = harness('normal', true);
    h.p.push([viewed(q39View), played, revealed, presentingAfterReveal]);
    expect(h.at(1).frame?.overlay).toMatchObject({ kind: 'glide', k: 1 });
    expect(h.at(1551).frame?.overlay).toMatchObject({ kind: 'damage', reduced: true });
    h.at(4250);
    expect(h.log).toEqual(['done at 4250']);
  });

  it('is done after the glide when the sides choose next, or when nothing is in reach', () => {
    const toAssign = harness();
    toAssign.p.push([viewed(q39View), played, presentingAfterMove]);
    toAssign.at(249);
    expect(toAssign.log).toEqual([]);
    expect(toAssign.at(250).phase).toBe('move');
    expect(toAssign.log).toEqual(['done at 250']);

    const quiet = harness();
    quiet.p.push([viewed(startView), ...quietEvents]);
    const shown = quiet.at(250);
    expect(quiet.log).toEqual(['done at 250']);
    expect([shown.phase, [...shown.skipped].sort()]).toEqual([
      'next',
      ['assign', 'damage', 'fallen', 'reveal'],
    ]);
  });

  it('plays the Fallen when a hoplite falls, and draws it on the board before the removal', () => {
    // As if e5 (6) had fallen.
    const fell = { ...revealed, removed: [6] };
    const h = harness();
    h.p.push([viewed(q39View), played, fell, presentingAfterReveal]);
    expect(h.at(3050).phase).toBe('fallen');
    expect(h.at(3100).frame).toEqual({
      board: played.board,
      overlay: { kind: 'fallen', removed: [6], after: revealed.board },
    });
    h.at(4249);
    expect(h.log).toEqual([]);
    expect([...h.at(4250).skipped]).toEqual(['assign']);
    expect(h.log).toEqual(['done at 4250']);
  });

  it('shows the end of the game after the Fallen, and sends nothing', () => {
    const h = harness();
    // Athens on e6 turns to strike e5's rear for its last 2 health.
    const before: View = {
      ...q39View,
      pieces: [
        { id: 0, side: 'A', tile: 'e6', facing: 0, health: 4, breadth: 0, attack: 0 },
        { id: 1, side: 'S', tile: 'e5', facing: 3, health: 2, breadth: 0, attack: 2 },
      ],
      walls: [],
      supports: [],
    };
    h.p.push([viewed(before), ...overEvents]);
    h.at(4249);
    expect(h.log).toEqual([]);
    h.at(4250);
    expect(h.log).toEqual(['A by annihilation at 4250']);
  });

  it('forgets everything on reset, so a new game shows at once', () => {
    const h = harness();
    h.p.push([viewed(q39View), played, revealed, presentingAfterReveal]);
    expect(h.at(300).frame).not.toBeNull();
    h.p.reset();
    const after = h.at(300);
    expect([after.view, after.frame, after.last, [...after.skipped]]).toEqual([
      null,
      null,
      null,
      [],
    ]);
    h.p.push([viewed(startView)]);
    expect(h.at(300)).toMatchObject({ view: startView, frame: null, phase: 'move' });
    h.at(5000);
    expect(h.log).toEqual([]);
  });

  it('says it is done once per view it has shown, and starts a new turn clean', () => {
    const h = harness();
    h.p.push([viewed(q39View), played, presentingAfterMove]);
    h.at(250);
    h.p.push([]);
    h.at(300);
    expect(h.log).toEqual(['done at 250']);
    const assign = {
      ...q39View,
      stage: {
        kind: 'assign',
        owes: [true, true],
        locked: [false, false],
        commits: [null, null],
        combat: { ...played.board, strikes: [], options: [], ranges: [] },
      },
    } as const;
    h.p.push([viewed(assign)]);
    expect(h.at(300).phase).toBe('assign');
    h.p.push([viewed(q39View)]);
    expect([h.at(300).phase, [...h.at(300).skipped]]).toEqual(['move', []]);
  });
});
