import { describe, expect, it } from 'vitest';

import type { Tree } from '../protocol/types';
import { rows, stepFrom } from './tree';

/** The start (0); the game c2-c3 (1), g8-g7 (2), d2-d3 (3); a variation b2-b3 from the start (4) that
 * goes on with h8-h7 (5); another, d8-d7, off the game's second move (6); and a third branch from the
 * start, e2-e3 (7). The game's third move fells two hoplites, one of each side's. */
const TREE: Tree = {
  nodes: [
    { parent: null, line: null, fell: [] },
    { parent: 0, line: '1. c2-c3:N', fell: [] },
    { parent: 1, line: '2. g8-g7:S', fell: [] },
    { parent: 2, line: '3. d2-d3:N xe5 xe6', fell: ['A', 'S'] },
    { parent: 0, line: '1. b2-b3:N', fell: [] },
    { parent: 4, line: '2. h8-h7:S', fell: [] },
    { parent: 1, line: '2. d8-d7:S', fell: [] },
    { parent: 0, line: '1. e2-e3:N', fell: [] },
  ],
  main: [0, 1, 2, 3],
};

describe('the move tree as rows (spec 9.3)', () => {
  it('lists the game, each variation indented after the move it replaces', () => {
    expect(rows(TREE)).toEqual([
      { node: 1, line: '1. c2-c3:N', fell: [], depth: 0, main: true },
      { node: 4, line: '1. b2-b3:N', fell: [], depth: 1, main: false },
      { node: 5, line: '2. h8-h7:S', fell: [], depth: 1, main: false },
      { node: 7, line: '1. e2-e3:N', fell: [], depth: 1, main: false },
      { node: 2, line: '2. g8-g7:S', fell: [], depth: 0, main: true },
      { node: 6, line: '2. d8-d7:S', fell: [], depth: 1, main: false },
      { node: 3, line: '3. d2-d3:N xe5 xe6', fell: ['A', 'S'], depth: 0, main: true },
    ]);
  });

  it('lists branches from the last position too, and nothing for a game with no moves', () => {
    const fromTip: Tree = {
      nodes: [...TREE.nodes.slice(0, 2), { parent: 1, line: '2. g8-g7:S', fell: [] }],
      main: [0, 1],
    };
    expect(rows(fromTip)).toEqual([
      { node: 1, line: '1. c2-c3:N', fell: [], depth: 0, main: true },
      { node: 2, line: '2. g8-g7:S', fell: [], depth: 1, main: false },
    ]);
    expect(rows({ nodes: [{ parent: null, line: null, fell: [] }], main: [0] })).toEqual([]);
  });

  it('steps back to the position before, and on along the line it is in', () => {
    expect([stepFrom(TREE, 3, -1), stepFrom(TREE, 1, -1), stepFrom(TREE, 0, -1)]).toEqual([
      2,
      0,
      null,
    ]);
    expect([stepFrom(TREE, 0, 1), stepFrom(TREE, 2, 1), stepFrom(TREE, 3, 1)]).toEqual([
      1,
      3,
      null,
    ]);
    // Off the game's line, forward follows the variation's own first continuation.
    expect([stepFrom(TREE, 4, 1), stepFrom(TREE, 5, 1), stepFrom(TREE, 6, 1)]).toEqual([
      5,
      null,
      null,
    ]);
    expect(stepFrom(TREE, 9, -1)).toBeNull();
  });
});
