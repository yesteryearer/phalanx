import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';

import MoveList from './MoveList.vue';

const ROWS = [
  { node: 1, line: '1. c2-c3:N', depth: 0, main: true },
  { node: 3, line: '1. b2-b3:N', depth: 1, main: false },
  { node: 2, line: '2. g8-g7:S', depth: 0, main: true },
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

  it('says so when there are no moves yet', () => {
    const list = mount(MoveList, { props: { rows: [], current: 0, pending: null } });
    expect([list.find('ol').exists(), list.find('.empty').text()]).toEqual([
      false,
      'No moves yet.',
    ]);
  });
});
