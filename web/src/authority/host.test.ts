import { describe, expect, it } from 'vitest';

import { type Exports, type Timers, answer, waker } from './host';

/** A fake module that answers every call with `out`, and records each call with its arguments. */
function fake(out: string): { exports: Exports; calls: unknown[][] } {
  const calls: unknown[][] = [];
  const record =
    (name: string) =>
    (...args: unknown[]): string => {
      calls.push([name, ...args]);
      return out;
    };
  const exports: Exports = {
    newGame: record('newGame'),
    legalActions: record('legalActions'),
    preview: record('preview'),
    position: record('position'),
    explore: record('explore'),
    submitAction: record('submitAction'),
    submitAssignment: record('submitAssignment'),
    presentationDone: record('presentationDone'),
    undo: record('undo'),
    exportRecord: record('exportRecord'),
    newComputerGame: record('newComputerGame'),
    nextWake: () => Number.NaN,
    wake: record('wake'),
  };
  return { exports, calls };
}

/** Timers that run only when told, at a fixed time, and say which are set. */
function fakeTimers(now: number): Timers & { pending: () => number[]; fire: () => void } {
  let id = 0;
  const set = new Map<number, { run: () => void; ms: number }>();
  return {
    now: () => now,
    setTimeout: (run, ms) => {
      set.set(++id, { run, ms });
      return id;
    },
    clearTimeout: (timer) => set.delete(timer),
    pending: () => [...set.values()].map((t) => t.ms),
    fire: () => {
      const due = [...set.entries()];
      set.clear();
      for (const [, t] of due) t.run();
    },
  };
}

const NOTHING = '{"ok":null,"events":[]}';

describe('the worker host (W9)', () => {
  it('calls the matching export with exact arguments', () => {
    const { exports, calls } = fake(NOTHING);
    const requests = [
      { id: 0, type: 'newGame', config: { date: '2026-09-26' } },
      { id: 1, type: 'newGame', config: { date: '2026-09-26', position: 'S M 20 4-0' } },
      { id: 2, type: 'legalActions' },
      { id: 2, type: 'legalActions', node: 3 },
      { id: 3, type: 'preview', action: 'g5-g6:NW' },
      { id: 3, type: 'preview', action: 'g5-g6:NW', node: 0 },
      { id: 4, type: 'position', node: 2 },
      { id: 4, type: 'explore', node: 1, action: 'g5-g6:NW', pairs: [[[5, 10]], [[6, 3]]] },
      { id: 4, type: 'submitAction', action: 'g5-g6:SW' },
      {
        id: 5,
        type: 'submitAssignment',
        side: 'S',
        pairs: [
          [6, 4],
          [7, 3],
        ],
      },
      { id: 6, type: 'presentationDone' },
      { id: 7, type: 'undo' },
      { id: 8, type: 'exportRecord' },
    ];
    for (const request of requests) answer(exports, request);
    expect(calls).toEqual([
      ['newGame', '2026-09-26', null],
      ['newGame', '2026-09-26', 'S M 20 4-0'],
      ['legalActions', null],
      ['legalActions', 3],
      ['preview', 'g5-g6:NW', null],
      ['preview', 'g5-g6:NW', 0],
      ['position', 2],
      ['explore', 1, 'g5-g6:NW', new Uint32Array([5, 10]), new Uint32Array([6, 3])],
      ['submitAction', 'g5-g6:SW'],
      ['submitAssignment', 'S', new Uint32Array([6, 4, 7, 3])],
      ['presentationDone'],
      ['undo'],
      ['exportRecord'],
    ]);
  });

  it("starts a game against Diogenes with the human's side, the seed and the strength", () => {
    const { exports, calls } = fake(NOTHING);
    const computer = { human: 'S', seed: 42, simulations: 10_000 };
    answer(exports, { id: 0, type: 'newGame', config: { date: '2026-09-27', computer } });
    answer(exports, {
      id: 1,
      type: 'newGame',
      config: { date: '2026-09-27', position: 'S M 20 4-0', computer },
    });
    expect(calls).toEqual([
      ['newComputerGame', '2026-09-27', 'S', 42, 10_000, null],
      ['newComputerGame', '2026-09-27', 'S', 42, 10_000, 'S M 20 4-0'],
    ]);
  });

  it('wakes the authority when the computer is due, with one timer at a time (M3)', () => {
    const { exports, calls } = fake(NOTHING);
    let due = 0;
    exports.nextWake = () => due;
    exports.wake = () => {
      calls.push(['wake']);
      due = Number.NaN;
      return '{"ok":null,"events":[{"type":"played"},{"type":"view"}]}';
    };
    const posted: unknown[] = [];
    const timers = fakeTimers(1000);
    const arm = waker(exports, (m) => posted.push(m), timers);
    arm();
    arm();
    expect(timers.pending()).toEqual([0]);
    expect(posted).toEqual([]);
    timers.fire();
    expect(calls).toEqual([['wake']]);
    expect(posted).toEqual([{ type: 'played' }, { type: 'view' }]);
    expect(timers.pending()).toEqual([]);
    arm();
    expect(timers.pending()).toEqual([]);
  });

  it('answers with the reply to the request id, then each event in order', () => {
    const { exports } = fake('{"ok":[1,2],"events":[{"type":"played"},{"type":"view"}]}');
    expect(answer(exports, { id: 7, type: 'legalActions' })).toEqual([
      { re: 7, ok: [1, 2] },
      { type: 'played' },
      { type: 'view' },
    ]);
    const refused = fake('{"err":{"code":"no-game","message":"no game has started"},"events":[]}');
    expect(answer(refused.exports, { id: 8, type: 'undo' })).toEqual([
      { re: 8, err: { code: 'no-game', message: 'no game has started' } },
    ]);
  });

  it('refuses a malformed message without calling the module', () => {
    const { exports, calls } = fake(NOTHING);
    const bad = { code: 'bad-request', message: 'not a well-formed request' };
    expect(answer(exports, { id: 3, type: 'resign', side: 'A' })).toEqual([{ re: 3, err: bad }]);
    // Without a usable id there is no request to answer, so the reply names none.
    expect(answer(exports, { id: 1.5, type: 'undo' })).toEqual([{ re: -1, err: bad }]);
    expect(answer(exports, 'undo')).toEqual([{ re: -1, err: bad }]);
    expect(calls).toEqual([]);
  });
});
