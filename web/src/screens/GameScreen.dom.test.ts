import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, describe, expect, it } from 'vitest';

import overEvents from '../../tests/fixtures/over.events';
import q39Assign from '../../tests/fixtures/q39.assign';
import q39Locked from '../../tests/fixtures/q39.locked';
import q39Played from '../../tests/fixtures/q39.played';
import q39Reveal from '../../tests/fixtures/q39.reveal';
import q39View from '../../tests/fixtures/q39.view';
import { Q39, fakeGame, viewed } from '../../tests/support/fake-game';
import GameScreen from './GameScreen.vue';
import HomeScreen from './HomeScreen.vue';

// Browsers give elements an inert property, which Vue sets; jsdom has none, so Vue would write the value
// into the attribute instead. This one reflects the attribute, as the browsers' does.
Object.defineProperty(HTMLElement.prototype, 'inert', {
  configurable: true,
  get(this: HTMLElement) {
    return this.hasAttribute('inert');
  },
  set(this: HTMLElement, on: boolean) {
    this.toggleAttribute('inert', on);
  },
});

/** The game screen on a fake authority, in the worked example's move window. */
async function inWorkedExample() {
  const h = fakeGame();
  const screen = mount(GameScreen, { props: { game: h.game }, attachTo: document.body });
  await h.game.start(Q39);
  await h.send(viewed(q39View));
  await flushPromises();
  return { h, screen };
}

const press = async (key: string): Promise<void> => {
  document.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
  await flushPromises();
};

/** Each control beside the board: its label, and whether it is disabled. */
const buttons = (screen: Awaited<ReturnType<typeof inWorkedExample>>['screen']) =>
  screen
    .findAll<HTMLButtonElement>('.side .buttons button')
    .map((b): [string, boolean] => [b.text(), b.element.disabled]);

afterEach(() => {
  document.body.innerHTML = '';
});

describe('the game screen (W12, spec 9.3)', () => {
  it('shows the turn, the score, what to do and the controls of a move window', async () => {
    const { screen } = await inWorkedExample();
    expect(screen.find('.turn').text()).toBe('Round 12 of 60 · Athens to move');
    expect(screen.findAll('.phase-bar .ph').map((p) => p.classes().join(' '))).toEqual([
      'ph now',
      'ph',
      'ph',
      'ph',
      'ph',
      'ph',
    ]);
    expect(screen.find('.say').text()).toBe('Athens’ move. Tap one of your hoplites.');
    const pips = screen.findAll('.pips');
    expect(pips.map((p) => [p.findAll('.pip').length, p.findAll('.pip.on').length])).toEqual([
      [5, 1],
      [5, 2],
    ]);
    expect(screen.findAll('.score .left').map((l) => l.text())).toEqual([
      '6 hoplites',
      '6 hoplites',
    ]);
    expect(buttons(screen)).toEqual([
      ['End turn', true],
      ['Cancel', true],
      ['Undo', true],
    ]);
    expect(screen.find('.key .rule').text()).toContain('less its armor where it is weakest struck');
    expect(screen.findAll('.key .bonus').map((c) => c.classes()[1])).toEqual(['armor', 'attack']);
    screen.unmount();
  });

  it('selects a hoplite, previews a move, and commits it with Enter; Esc clears (spec 9.4)', async () => {
    const { h, screen } = await inWorkedExample();
    await screen.find('g.glyph[data-piece="5"] circle.shield').trigger('click');
    expect(screen.findAll('polygon.kite')).toHaveLength(21);
    expect(screen.find('.say').text()).toMatch(/^Tap a corner/);
    await screen.find('polygon.kite[data-action="g5-g6:NW"]').trigger('click');
    await flushPromises();
    expect(h.calls.at(-1)).toEqual({ type: 'preview', action: 'g5-g6:NW' });
    expect(screen.findAll('.board g.badge').map((b) => b.text())).toEqual([
      '0',
      '0–1',
      '1',
      '0–1',
      '0',
      '0',
    ]);
    expect(buttons(screen)[0]).toEqual(['End turn', false]);
    await press('Escape');
    expect(screen.findAll('polygon.kite')).toHaveLength(0);
    await screen.find('g.glyph[data-piece="5"] circle.shield').trigger('click');
    await screen.find('polygon.kite[data-action="g5-g6:NW"]').trigger('click');
    await press('Enter');
    expect(h.calls.at(-1)).toEqual({ type: 'submitAction', action: 'g5-g6:NW' });
    screen.unmount();
  });

  it('assigns with taps and locks in with the button (spec 9.5)', async () => {
    const { h, screen } = await inWorkedExample();
    await h.send(...q39Played);
    await h.at(250);
    await h.send(viewed(q39Assign));
    await flushPromises();
    expect(screen.findAll('.chip').map((c) => c.text())).toEqual([
      'Athens · choosing',
      'Sparta · choosing',
    ]);
    expect(buttons(screen)).toEqual([
      ['Lock in', true],
      ['Undo', false],
    ]);
    await screen.find('g.glyph[data-piece="9"] circle.shield').trigger('click');
    await screen.find('.side .buttons .btn.primary').trigger('click');
    expect(h.calls.at(-1)).toEqual({ type: 'submitAssignment', side: 'A', pairs: [[5, 9]] });
    screen.unmount();
  });

  it('shows the result over the board, and can be closed to look the game over (W13)', async () => {
    const { h, screen } = await inWorkedExample();
    await h.send({ type: 'gameOver', result: 'A', reason: 'annihilation' });
    await flushPromises();
    const panel = screen.find('.curtain [role="dialog"]');
    expect(panel.find('h2').text()).toBe('Athens destroyed Sparta’s last hoplite');
    await panel.findAll('button')[0]?.trigger('click');
    await panel.findAll('button')[1]?.trigger('click');
    expect(Object.keys(screen.emitted())).toEqual(expect.arrayContaining(['rematch', 'home']));
    await screen.find('.curtain button:nth-child(3)').trigger('click');
    expect(screen.find('.curtain').exists()).toBe(false);
    screen.unmount();
  });

  it('holds the game still behind the result until it is closed', async () => {
    const h = fakeGame();
    const screen = mount(GameScreen, { props: { game: h.game }, attachTo: document.body });
    await h.game.start('A M 7 0-0 AHe6N4 SHe5S2');
    await h.send(...overEvents);
    await h.at(4000);
    await flushPromises();
    // The result takes the focus, and the game behind it takes no keys, taps or focus.
    const panel = screen.find('.curtain [role="dialog"]');
    expect(document.activeElement).toBe(panel.element);
    expect(screen.find('.play').attributes('inert')).toBe('');
    const calls = h.calls.length;
    await press('ArrowLeft');
    expect(h.calls).toHaveLength(calls);
    await panel.findAll('button')[2]?.trigger('click');
    expect(screen.find('.play').attributes('inert')).toBeUndefined();
    await press('ArrowLeft');
    expect(h.calls.slice(-2)).toEqual([
      { type: 'position', node: 0 },
      { type: 'legalActions', node: 0 },
    ]);
    screen.unmount();
  });

  it('says so when the engine stops', async () => {
    const { h, screen } = await inWorkedExample();
    h.fail();
    await flushPromises();
    expect(screen.find('.curtain [role="alert"] h2').text()).toBe(
      'The game engine stopped working',
    );
    expect(screen.find('.play').attributes('inert')).toBe('');
    await screen.find('g.glyph[data-piece="5"] circle.shield').trigger('click');
    await screen.find('polygon.kite[data-action="g5-g6:NW"]').trigger('click');
    await press('Enter');
    expect(h.calls.filter((c) => c.type === 'submitAction')).toEqual([]);
    screen.unmount();
  });

  it('looks back at a position from the move list, and comes back with the arrow or the button', async () => {
    const { h, screen } = await inWorkedExample();
    await h.send(...q39Played);
    await h.at(250);
    await h.send(viewed(q39Assign), viewed(q39Locked), ...q39Reveal);
    await h.at(4250);
    await flushPromises();
    const items = () => screen.findAll('.move-list li').map((li) => li.text());
    expect(items()).toEqual(['Start', '23. g5-g6:NW [A: g6>f6] [S: e5>e4]']);
    expect(screen.find('.move-list button.current').text()).toBe(
      '23. g5-g6:NW [A: g6>f6] [S: e5>e4]',
    );
    await screen.find('.move-list .start button').trigger('click');
    await flushPromises();
    expect(h.calls.slice(-2)).toEqual([
      { type: 'position', node: 0 },
      { type: 'legalActions', node: 0 },
    ]);
    expect(screen.find('.looking').text()).toBe('Looking at the start of the game.');
    expect(screen.find('.move-list button.current').text()).toBe('Start');
    expect(buttons(screen).map(([text]) => text)).toEqual([
      'End turn',
      'Cancel',
      'Back to the game',
    ]);
    await press('ArrowRight');
    expect(screen.find('.looking').exists()).toBe(false);
    await screen.find('.move-list .start button').trigger('click');
    await flushPromises();
    await screen.findAll('.side .buttons button').at(-1)?.trigger('click');
    expect(screen.find('.looking').exists()).toBe(false);
    screen.unmount();
  });

  it('offers Undo only in a local game', async () => {
    const { h, screen } = await inWorkedExample();
    await h.send(viewed({ ...q39View, you: 'A' }));
    await flushPromises();
    expect(buttons(screen).map(([text]) => text)).toEqual(['End turn', 'Cancel']);
    screen.unmount();
  });
});

describe('the home screen (spec 9.2)', () => {
  it('offers a game against Diogenes first, then a local test game', async () => {
    const home = mount(HomeScreen);
    expect(home.find('h1').text()).toBe('Phalanx');
    const [computer, local] = home.findAll('button');
    expect([computer?.text(), local?.text()]).toEqual(['Play against Diogenes', 'Local test game']);
    await computer?.trigger('click');
    await local?.trigger('click');
    expect([home.emitted('computer'), home.emitted('local')]).toEqual([[[]], [[]]]);
  });
});
