import { type DOMWrapper, mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';

import NewGameScreen from './NewGameScreen.vue';

const values = (inputs: DOMWrapper<Element>[]): string[] =>
  inputs.map((i) => (i.element as HTMLInputElement).value);

describe('the New game screen against Diogenes (spec 9.2, M3)', () => {
  it("offers the sides and Diogenes' strengths, with Athens and 10,000 chosen at first", () => {
    const w = mount(NewGameScreen);
    expect(values(w.findAll('input[name="side"]'))).toEqual(['A', 'S', 'random']);
    expect(values(w.findAll('input[name="strength"]'))).toEqual([
      '3000',
      '10000',
      '30000',
      '100000',
    ]);
    const checked = w.findAll('input').filter((i) => (i.element as HTMLInputElement).checked);
    expect(values(checked)).toEqual(['A', '10000']);
  });

  it('names the Diogenes it plays: v0.2, as the engine does', () => {
    expect(mount(NewGameScreen).find('.lead').text()).toMatch(/^Diogenes v0\.2 searches ahead/);
  });

  it('starts with the choices made, and goes back home', async () => {
    const w = mount(NewGameScreen);
    await w.find('#side-S').setValue(true);
    await w.find('#strength-100000').setValue(true);
    await w.find('button.primary').trigger('click');
    expect(w.emitted('start')).toEqual([[{ side: 'S', simulations: 100_000 }]]);
    await w.find('#side-random').setValue(true);
    await w.find('button.primary').trigger('click');
    expect(w.emitted('start')?.[1]).toEqual([{ side: 'random', simulations: 100_000 }]);
    await w.find('button:not(.primary)').trigger('click');
    expect(w.emitted('home')).toHaveLength(1);
  });
});
