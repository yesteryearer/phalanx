import { describe, expect, it } from 'vitest';

import q39Assign from '../../tests/fixtures/q39.assign';
import q39Locked from '../../tests/fixtures/q39.locked';
import { complete, nextAssigning, picksOnBoard, startAssigning, whoAssigns } from './assign';

const combat = q39Assign.stage.combat;
// The worked example after g5-g6:NW: Athens' g6 (5) chooses f6 (9) or g7 (10); Sparta's e5 (6) chooses
// e4 (4) or d4 (3).
const [G6, F6, G7, E8, E5, E4, D4] = [5, 9, 10, 11, 6, 4, 3];

describe('assigning attacks (W4, spec 9.5)', () => {
  it('selects the first striker still to assign', () => {
    expect(startAssigning(combat, 'A')).toEqual({
      side: 'A',
      strikers: [{ striker: G6, targets: [F6, G7] }],
      picks: new Map(),
      selected: G6,
    });
  });

  it('assigns a tapped target and moves on, switches strikers, and ignores anything else', () => {
    let a = startAssigning(combat, 'A');
    expect(complete(a)).toBe(false);
    a = nextAssigning(a, { kind: 'piece', piece: G7 }).state;
    expect([a.picks, a.selected, complete(a)]).toEqual([new Map([[G6, G7]]), null, true]);
    a = nextAssigning(a, { kind: 'piece', piece: G6 }).state;
    expect(a.selected).toBe(G6);
    a = nextAssigning(a, { kind: 'piece', piece: F6 }).state;
    expect([a.picks, a.selected]).toEqual([new Map([[G6, F6]]), null]);
    const before = a;
    for (const piece of [E8, E5, E4]) {
      expect(nextAssigning(a, { kind: 'piece', piece })).toEqual({ state: before, submit: null });
    }
  });

  it('clears the selection on Esc, and locks in only once every striker has a target', () => {
    const fresh = startAssigning(combat, 'A');
    expect(nextAssigning(fresh, { kind: 'escape' }).state.selected).toBeNull();
    expect(nextAssigning(fresh, { kind: 'lock' })).toEqual({ state: fresh, submit: null });
    const picked = nextAssigning(fresh, { kind: 'piece', piece: F6 }).state;
    expect(nextAssigning(picked, { kind: 'lock' })).toEqual({
      state: picked,
      submit: { side: 'A', pairs: [[G6, F6]] },
    });
  });

  it('lets the side that moved assign first in a local game, then the other side', () => {
    expect(whoAssigns(q39Assign)).toBe('A');
    expect(whoAssigns(q39Locked)).toBe('S');
    const sparta = startAssigning(combat, 'S');
    expect([sparta.selected, sparta.strikers]).toEqual([E5, [{ striker: E5, targets: [E4, D4] }]]);
    expect(whoAssigns({ ...q39Locked, stage: { kind: 'presenting' } })).toBeNull();
  });

  it('shows every pick made so far: those locked in and those being chosen', () => {
    const choosing = nextAssigning(startAssigning(combat, 'S'), { kind: 'piece', piece: E4 }).state;
    expect(picksOnBoard(q39Locked, choosing)).toEqual(
      new Map([
        [G6, F6],
        [E5, E4],
      ]),
    );
    expect(picksOnBoard(q39Assign, startAssigning(combat, 'A'))).toEqual(new Map());
  });
});
