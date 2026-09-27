import { describe, expect, it } from 'vitest';

import { isRequest, replyId } from './guards';

describe('request guard (W9)', () => {
  it('accepts every well-formed request', () => {
    for (const request of [
      { id: 0, type: 'newGame', config: { date: '2026-09-26' } },
      { id: 1, type: 'newGame', config: { date: '2026-09-26', position: 'A M 1 0-0' } },
      {
        id: 1,
        type: 'newGame',
        config: { date: '2026-09-27', computer: { human: 'S', seed: 2 ** 53 - 1, simulations: 1 } },
      },
      { id: 2, type: 'legalActions' },
      { id: 2, type: 'legalActions', node: 3 },
      { id: 3, type: 'preview', action: 'g5-g6:NW' },
      { id: 3, type: 'preview', action: 'g5-g6:NW', node: 0 },
      { id: 4, type: 'position', node: 2 },
      { id: 4, type: 'explore', node: 1, action: 'g5-g6:NW', pairs: [[[5, 10]], [[6, 3]]] },
      { id: 4, type: 'explore', node: 0, action: 'c2-c3:N', pairs: [[], []] },
      { id: 4, type: 'submitAction', action: 'g5-g6:NW' },
      { id: 5, type: 'submitAssignment', side: 'A', pairs: [[5, 9]] },
      { id: 6, type: 'submitAssignment', side: 'S', pairs: [] },
      { id: 7, type: 'presentationDone' },
      { id: 8, type: 'undo' },
      { id: 2 ** 53 - 1, type: 'exportRecord' },
    ]) {
      expect(isRequest(request), JSON.stringify(request)).toBe(true);
    }
  });

  it('refuses anything else', () => {
    for (const message of [
      null,
      7,
      'undo',
      [{ id: 1, type: 'undo' }],
      { type: 'undo' },
      { id: -1, type: 'undo' },
      { id: 1.5, type: 'undo' },
      { id: '1', type: 'undo' },
      { id: 1, type: 'resign', side: 'A' },
      { id: 1, type: 'newGame' },
      { id: 1, type: 'newGame', config: { position: 'A M 1 0-0' } },
      { id: 1, type: 'newGame', config: { date: 20260926 } },
      { id: 1, type: 'newGame', config: { date: '2026-09-26', position: null } },
      // The module itself refuses a seed or a budget out of range; the guard checks their kinds.
      ...[
        'yes',
        { human: 'X', seed: 1, simulations: 10 },
        { human: 'A', seed: '1', simulations: 10 },
        { human: 'A', simulations: 10 },
        { human: 'A', seed: 1, simulations: -1 },
        { human: 'A', seed: 1, simulations: 1.5 },
        { human: 'A', seed: 1, simulations: 2 ** 32 },
      ].map((computer) => ({ id: 1, type: 'newGame', config: { date: '2026-09-27', computer } })),
      { id: 1, type: 'preview' },
      { id: 1, type: 'preview', action: 'g5-g6:NW', node: -1 },
      { id: 1, type: 'legalActions', node: 1.5 },
      { id: 1, type: 'legalActions', node: '0' },
      { id: 1, type: 'position' },
      { id: 1, type: 'position', node: 2 ** 32 },
      { id: 1, type: 'explore', node: 0, action: 'c2-c3:N', pairs: [[]] },
      { id: 1, type: 'explore', node: 0, action: 'c2-c3:N', pairs: [[], [[5]]] },
      { id: 1, type: 'explore', node: 0, pairs: [[], []] },
      { id: 1, type: 'explore', action: 'c2-c3:N', pairs: [[], []] },
      { id: 1, type: 'submitAction', action: 5 },
      { id: 1, type: 'submitAssignment', side: 'X', pairs: [] },
      { id: 1, type: 'submitAssignment', side: 'A' },
      { id: 1, type: 'submitAssignment', side: 'A', pairs: [[5]] },
      { id: 1, type: 'submitAssignment', side: 'A', pairs: [[5, 9, 1]] },
      { id: 1, type: 'submitAssignment', side: 'A', pairs: [[5, -1]] },
      { id: 1, type: 'submitAssignment', side: 'A', pairs: [[5, 1.5]] },
      { id: 1, type: 'submitAssignment', side: 'A', pairs: [[5, 2 ** 32]] },
      { id: 1, type: 'submitAssignment', side: 'A', pairs: [['5', 9]] },
    ]) {
      expect(isRequest(message), JSON.stringify(message)).toBe(false);
    }
  });

  it('names the request a reply answers, or none', () => {
    expect(replyId({ id: 3, type: 'resign' })).toBe(3);
    for (const message of [{ id: 1.5 }, { id: -2 }, { type: 'undo' }, 'undo', null, [3]]) {
      expect(replyId(message), JSON.stringify(message)).toBe(-1);
    }
  });
});
