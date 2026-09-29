import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';

import MoveList from './MoveList.vue';

const ROWS = [
  { node: 1, line: '1. c2-c3:N', fell: [], depth: 0, main: true },
  { node: 3, line: '1. b2-b3:N', fell: [], depth: 1, main: false },
  { node: 2, line: '2. g8-g7:S', fell: [], depth: 0, main: true },
];

describe('the move list (spec 9.3)', () => {
  it('lists the start, the game and its variations, marking the position on the board', () => {
    const list = mount(MoveList, { props: { rows: ROWS, current: 3, pending: '3. d2-d3:N' } });
    const items = list.findAll('li');
    expect(items.map((li) => li.text())).toEqual([
      'Start',
      '1. c2-c3:N',
      '1. b2-b3:N',
      '2. g8-g7:S',
      '3. d2-d3:N',
    ]);
    expect(items.map((li) => li.classes().join(' '))).toEqual([
      'move start',
      'move main',
      'move variation',
      'move main',
      'move pending',
    ]);
    expect(items[2]?.attributes('style')).toBe('--depth: 1;');
    expect(list.findAll('button.current').map((b) => b.text())).toEqual(['1. b2-b3:N']);
    expect(list.find('[aria-current="step"]').text()).toBe('1. b2-b3:N');
    expect(items[4]?.find('button').exists()).toBe(false);
  });

  it('marks the pending turn as the position on the board while its targets are chosen', () => {
    const list = mount(MoveList, { props: { rows: ROWS, current: null, pending: '3. d2-d3:N' } });
    expect(list.findAll('.current').map((e) => e.text())).toEqual(['3. d2-d3:N']);
    expect(list.find('li.pending').attributes('aria-current')).toBe('step');
  });

  it('puts a chosen position on the board', async () => {
    const list = mount(MoveList, { props: { rows: ROWS, current: 2, pending: null } });
    await list.findAll('button')[0]?.trigger('click');
    await list.findAll('button')[2]?.trigger('click');
    expect(list.emitted('select')).toEqual([[0], [3]]);
  });

  it("colours each mark by its side: a fallen hoplite's, or the scorer's (spec 5.4)", () => {
    const rows = [
      { node: 1, line: '20. g6-g5:SW [A: e5>f6] [S: f6>e5] xf5 xf6', fell: ['A', 'S'] as const },
      { node: 2, line: '28. b4-b3:NE [S: b3>c4] xc4 +A', fell: ['A'] as const },
    ].map((row) => ({ ...row, depth: 0, main: true }));
    const list = mount(MoveList, { props: { rows, current: 2, pending: null } });
    const buttons = list.findAll('li.main button');
    expect(buttons.map((b) => b.text())).toEqual([
      '20. g6-g5:SW [A: e5>f6] [S: f6>e5] xf5 xf6',
      '28. b4-b3:NE [S: b3>c4] xc4 +A',
    ]);
    const marks = buttons.map((b) =>
      b.findAll('.mark').map((m) => `${m.text()} ${m.classes().join(' ')}`),
    );
    expect(marks).toEqual([
      ['xf5 mark athens', 'xf6 mark sparta'],
      ['xc4 mark athens', '+A mark athens'],
    ]);
  });

  it('says so when there are no moves yet', () => {
    const list = mount(MoveList, { props: { rows: [], current: 0, pending: null } });
    expect([list.find('ol').exists(), list.find('.empty').text()]).toEqual([
      false,
      'No moves yet.',
    ]);
  });
});
