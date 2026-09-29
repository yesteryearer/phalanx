import { describe, expect, it } from 'vitest';

import q39Assign from '../../tests/fixtures/q39.assign';
import q39Explored from '../../tests/fixtures/q39.explored';
import q39Locked from '../../tests/fixtures/q39.locked';
import q39Next from '../../tests/fixtures/q39.next';
import q39Played from '../../tests/fixtures/q39.played';
import q39Preview from '../../tests/fixtures/q39.preview';
import q39Reveal from '../../tests/fixtures/q39.reveal';
import q39View from '../../tests/fixtures/q39.view';
import startActions from '../../tests/fixtures/start.actions';
import startView from '../../tests/fixtures/start.view';
import { Q39, fakeGame, viewed } from '../../tests/support/fake-game';
import { DEFAULTS } from '../settings/settings';

/** A local game from the worked example, its turn 23 played out and Sparta's move window open. */
async function afterTurn23() {
  const h = fakeGame();
  await h.game.start(Q39);
  await h.send(viewed(q39View), ...q39Played);
  await h.at(250);
  await h.send(viewed(q39Assign), viewed(q39Locked), ...q39Reveal);
  await h.at(4250);
  await h.send(viewed(q39Next));
  return h;
}

/** Plays g5-g6:NW from the start as a variation, g6 striking g7 and e5 striking d4. */
async function variationFromStart(h: ReturnType<typeof fakeGame>): Promise<void> {
  await h.game.select(0);
  h.game.tap({ kind: 'piece', piece: 5 });
  h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
  await h.settle();
  h.game.endTurn();
  await h.settle();
  h.game.tap({ kind: 'piece', piece: 10 });
  h.game.key('Enter');
  h.game.tap({ kind: 'piece', piece: 3 });
  h.game.lockIn();
  await h.settle();
}

describe('the game controller (W12)', () => {
  it('starts a local test game, and asks for the legal actions when a move window opens', async () => {
    const h = fakeGame();
    await h.game.start(Q39);
    expect(h.calls).toEqual([{ type: 'newGame', config: { date: '2026-09-26', position: Q39 } }]);
    await h.send(viewed(q39View));
    expect(h.calls.at(-1)).toEqual({ type: 'legalActions' });
    expect(h.game.status.value).toBe('Athens’ move. Tap one of your hoplites.');
    expect(h.game.turn.value).toEqual({ round: 12, of: 60, side: 'A' });
    expect(h.game.score.value).toEqual({ points: [1, 2], pieces: [6, 6], toWin: 5 });
    expect(h.game.controls.value).toEqual({
      endTurn: { shown: true, enabled: false },
      cancel: { shown: true, enabled: false },
      lock: { shown: false, enabled: false },
      undo: { shown: true, enabled: false },
      back: { shown: false, enabled: false },
    });
    expect(h.game.phases.value).toEqual(['now', '', '', '', '', '']);
  });

  it('selects, previews and commits a move by taps and Enter (spec 9.4)', async () => {
    const h = fakeGame();
    await h.game.start(Q39);
    await h.send(viewed(q39View));
    h.game.tap({ kind: 'piece', piece: 5 });
    expect(h.game.scene.value?.kites).toHaveLength(21);
    expect(h.game.controls.value.cancel.enabled).toBe(true);
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    await h.settle();
    expect(h.calls.at(-1)).toEqual({ type: 'preview', action: 'g5-g6:NW' });
    expect(h.game.scene.value?.badges.map((b) => b.text)).toEqual([
      '0',
      '0–1',
      '1',
      '0–1',
      '0',
      '0',
    ]);
    expect(h.game.controls.value.endTurn).toEqual({ shown: true, enabled: true });
    // The preview is kept for this window: coming back to the move asks for nothing new.
    h.game.tap({ kind: 'kite', action: 'g5-h6:N' });
    await h.settle();
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    await h.settle();
    expect(h.calls.filter((c) => c.type === 'preview').map((c) => c.action)).toEqual([
      'g5-g6:NW',
      'g5-h6:N',
    ]);
    h.game.key('Escape');
    expect(h.game.scene.value?.kites).toEqual([]);
    h.game.tap({ kind: 'tile', tile: 'g5' });
    expect(h.game.scene.value?.kites).toHaveLength(21);
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    h.game.key('Enter');
    expect(h.calls.at(-1)).toEqual({ type: 'submitAction', action: 'g5-g6:NW' });
  });

  it('plays the move, opens the assignment for each side in turn, and locks the picks in (spec 9.5)', async () => {
    const h = fakeGame();
    await h.game.start(Q39);
    await h.send(viewed(q39View));
    h.game.tap({ kind: 'piece', piece: 5 });
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    h.game.key('Enter');
    await h.send(...q39Played);
    expect(h.game.scene.value?.glyphs.find((g) => g.id === 5)?.tile).toBe('g6');
    expect(h.game.controls.value.endTurn.shown).toBe(false);
    expect(h.game.status.value).toBe('Athens moves.');
    await h.at(250);
    expect(h.calls.at(-1)).toEqual({ type: 'presentationDone' });
    await h.send(viewed(q39Assign));
    expect(h.game.status.value).toMatch(/^Athens assigns attacks\./);
    expect(h.game.scene.value?.acting).toBe('A');
    expect(h.game.chips.value).toEqual([
      { side: 'A', text: 'Athens · choosing' },
      { side: 'S', text: 'Sparta · choosing' },
    ]);
    expect(h.game.scene.value?.rings).toHaveLength(2);
    h.game.tap({ kind: 'piece', piece: 9 });
    expect(h.game.controls.value.lock).toEqual({ shown: true, enabled: true });
    h.game.key('Enter');
    expect(h.calls.at(-1)).toEqual({ type: 'submitAssignment', side: 'A', pairs: [[5, 9]] });
    await h.send(viewed(q39Locked));
    expect(h.game.status.value).toMatch(/^Sparta assigns attacks\./);
    expect(h.game.scene.value?.acting).toBe('S');
    expect(h.game.chips.value[0]).toEqual({ side: 'A', text: 'Athens · locked in' });
    h.game.tap({ kind: 'piece', piece: 4 });
    h.game.lockIn();
    expect(h.calls.at(-1)).toEqual({ type: 'submitAssignment', side: 'S', pairs: [[6, 4]] });
    await h.send(...q39Reveal);
    await h.at(300);
    expect(h.game.phases.value).toEqual(['done', 'done', 'now', '', '', '']);
    expect(h.game.chips.value.map((c) => c.text)).toEqual([
      'Athens · locked in',
      'Sparta · locked in',
    ]);
    // The reveal arrived at 250: Damage from 1550, and done at 3050, since nobody falls (spec 3.9).
    await h.at(1600);
    expect(h.game.status.value).toBe(
      'Every strike lands at the same moment. Health drops by the number shown.',
    );
    await h.at(3049);
    expect(h.calls.filter((c) => c.type === 'presentationDone')).toHaveLength(1);
    await h.at(3050);
    expect(h.calls.filter((c) => c.type === 'presentationDone')).toHaveLength(2);
  });

  it('takes a move back, shows the end of the game, and copies the record', async () => {
    const h = fakeGame();
    await h.game.start();
    await h.send(viewed(startView));
    expect(h.calls[0]).toEqual({ type: 'newGame', config: { date: '2026-09-26' } });
    await h.send(viewed({ ...startView, undoable: true, moves: ['1. c2-c3:N'] }));
    expect(h.game.controls.value.undo).toEqual({ shown: true, enabled: true });
    await h.game.undo();
    expect(h.calls.at(-1)).toEqual({ type: 'undo' });
    expect(await h.game.record()).toBe('[Game "Phalanx"]\n');
    expect(h.game.over.value).toBeNull();
    await h.send({ type: 'gameOver', result: 'S', reason: 'centre' });
    expect(h.game.over.value).toEqual({
      result: 'S',
      reason: 'centre',
      words: 'Sparta held the centre for 5 points',
    });
  });

  it('says when a request is refused, and when the authority stops working', async () => {
    const h = fakeGame();
    await h.game.start(Q39);
    await h.send(viewed(q39View));
    h.refuse('submitAction');
    h.game.tap({ kind: 'piece', piece: 5 });
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    h.game.endTurn();
    await h.settle();
    expect(h.game.notice.value).toBe('Not accepted: not now');
    expect(h.game.failed.value).toBe(false);
    h.fail();
    expect(h.game.failed.value).toBe(true);
  });

  it('drops a preview meant for a move window that has closed', async () => {
    const h = fakeGame();
    await h.game.start(Q39);
    await h.send(viewed(q39View));
    h.game.tap({ kind: 'piece', piece: 5 });
    const release = h.hold('preview');
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    // The move is played before its preview comes, then taken back: the same position, a new window.
    h.game.key('Enter');
    await h.send(...q39Played);
    await h.at(250);
    await h.send(viewed(q39Assign));
    await h.game.undo();
    await h.send(viewed({ ...q39View }));
    release(q39Preview);
    await h.settle();
    h.game.tap({ kind: 'piece', piece: 5 });
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    await h.settle();
    expect(h.calls.filter((c) => c.type === 'preview')).toHaveLength(2);
    expect(h.game.scene.value?.badges).toHaveLength(6);
  });

  it('drops legal actions meant for a move window that has closed', async () => {
    const h = fakeGame();
    await h.game.start(Q39);
    const release = h.hold('legalActions');
    await h.send(viewed(q39View));
    // A rematch opens a new window before the legal actions come.
    await h.game.start(Q39);
    await h.send(viewed({ ...q39View }));
    release(startActions);
    await h.settle();
    h.game.tap({ kind: 'piece', piece: 5 });
    expect(h.game.scene.value?.kites).toHaveLength(21);
  });

  it('forgets the last game when a new one starts, even mid-animation', async () => {
    const h = fakeGame();
    await h.game.start(Q39);
    await h.send(viewed(q39View), ...q39Played);
    expect(h.game.status.value).toBe('Athens moves.');
    await h.game.start();
    expect([h.game.scene.value, h.game.status.value, h.game.over.value]).toEqual([null, '', null]);
    await h.send(viewed(startView));
    expect(h.game.status.value).toBe('Athens’ move. Tap one of your hoplites.');
    expect(h.calls.at(-1)).toEqual({ type: 'legalActions' });
  });

  it('looks back at any position of the game, and comes back to it (spec 9.3)', async () => {
    const h = await afterTurn23();
    const tip = {
      rows: [
        { node: 1, line: '23. g5-g6:NW [A: g6>f6] [S: e5>e4]', fell: [], depth: 0, main: true },
      ],
      current: 1,
      pending: null,
    };
    expect(h.game.tree.value).toEqual(tip);
    expect([h.game.browsing.value, h.game.controls.value.back.shown]).toEqual([null, false]);
    h.game.key('ArrowLeft');
    await h.settle();
    expect(h.calls.slice(-2)).toEqual([
      { type: 'position', node: 0 },
      { type: 'legalActions', node: 0 },
    ]);
    expect(h.game.browsing.value).toBe('Looking at the start of the game.');
    expect(h.game.tree.value.current).toBe(0);
    expect(h.game.turn.value).toEqual({ round: 12, of: 60, side: 'A' });
    expect(h.game.score.value).toEqual({ points: [1, 2], pieces: [6, 6], toWin: 5 });
    expect(h.game.scene.value?.glyphs.find((g) => g.id === 5)?.tile).toBe('g5');
    expect(h.game.status.value).toBe('Athens’ move. Tap one of your hoplites.');
    expect(h.game.controls.value).toEqual({
      endTurn: { shown: true, enabled: false },
      cancel: { shown: true, enabled: false },
      lock: { shown: false, enabled: false },
      undo: { shown: false, enabled: false },
      back: { shown: true, enabled: true },
    });
    // Forward from the start is the game's next position, which is where the game stands.
    h.game.key('ArrowRight');
    expect([h.game.browsing.value, h.game.tree.value.current]).toEqual([null, 1]);
    await h.game.select(0);
    h.game.back();
    expect(h.game.browsing.value).toBeNull();
  });

  it('plays a variation from a position, both sides choosing openly (spec 9.3)', async () => {
    const h = await afterTurn23();
    await h.game.select(0);
    h.game.tap({ kind: 'piece', piece: 5 });
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    await h.settle();
    expect(h.calls.at(-1)).toEqual({ type: 'preview', action: 'g5-g6:NW', node: 0 });
    h.game.endTurn();
    await h.settle();
    expect(h.game.status.value).toMatch(/^Athens assigns attacks\./);
    expect(h.game.scene.value?.rings).toHaveLength(2);
    h.game.tap({ kind: 'piece', piece: 10 });
    h.game.key('Enter');
    expect(h.game.status.value).toMatch(/^Sparta assigns attacks\./);
    expect(h.game.chips.value.map((c) => c.text)).toEqual([
      'Athens · locked in',
      'Sparta · choosing',
    ]);
    h.game.tap({ kind: 'piece', piece: 3 });
    h.game.lockIn();
    await h.settle();
    expect(h.calls.slice(-3)).toEqual([
      { type: 'explore', node: 0, action: 'g5-g6:NW', pairs: [[[5, 10]], [[6, 3]]] },
      { type: 'position', node: 2 },
      { type: 'legalActions', node: 2 },
    ]);
    await h.send(viewed(q39Explored));
    expect(h.game.tree.value.rows.map((r) => [r.node, r.depth])).toEqual([
      [1, 0],
      [2, 1],
    ]);
    expect(h.game.tree.value.current).toBe(2);
  });

  it('tells the board whose move or picks it shows, for their colours', async () => {
    const h = await afterTurn23();
    expect(h.game.scene.value?.acting).toBe('S');
    await h.game.select(0);
    expect(h.game.scene.value?.acting).toBe('A');
    h.game.tap({ kind: 'piece', piece: 5 });
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    await h.settle();
    h.game.endTurn();
    await h.settle();
    // In the variation Athens picks first, then Sparta.
    expect(h.game.scene.value?.acting).toBe('A');
    h.game.tap({ kind: 'piece', piece: 10 });
    h.game.key('Enter');
    expect(h.game.scene.value?.acting).toBe('S');
  });

  it('keeps the hoplite chosen in the game while a variation is played (spec 9.3)', async () => {
    const h = await afterTurn23();
    h.game.tap({ kind: 'piece', piece: 10 });
    await variationFromStart(h);
    // The authority sends the game's view again, only its tree grown by the variation.
    await h.send(viewed(q39Explored));
    h.game.back();
    expect(h.game.status.value).toBe(
      'Tap a corner: the hoplite moves to that tile and faces that way. Corners on its own tile turn it where it stands.',
    );
    // The game's move window stayed open: its legal actions were not asked for again.
    const live = h.calls.filter((c) => c.type === 'legalActions' && c.node === undefined);
    expect(live).toHaveLength(2);
  });

  it('keeps the targets chosen in the game while a variation is played (spec 9.3)', async () => {
    const h = fakeGame();
    h.answer('explore', 1);
    await h.game.start(Q39);
    await h.send(viewed(q39View), ...q39Played);
    await h.at(250);
    await h.send(viewed(q39Assign));
    h.game.tap({ kind: 'piece', piece: 9 });
    await variationFromStart(h);
    const variation = { parent: 0, line: '23. g5-g6:NW [A: g6>g7] [S: e5>d4]', fell: [] };
    const tree = { ...q39Assign.tree, nodes: [...q39Assign.tree.nodes, variation] };
    await h.send(viewed({ ...q39Assign, tree }));
    h.game.back();
    expect(h.game.controls.value.lock).toEqual({ shown: true, enabled: true });
    h.game.key('Enter');
    expect(h.calls.at(-1)).toEqual({ type: 'submitAssignment', side: 'A', pairs: [[5, 9]] });
  });

  it('treats a turn whose targets are being chosen as the game position, the one before as history', async () => {
    const h = fakeGame();
    await h.game.start(Q39);
    await h.send(viewed(q39View), ...q39Played);
    await h.at(250);
    await h.send(viewed(q39Assign));
    expect(h.game.tree.value).toEqual({ rows: [], current: null, pending: '23. g5-g6:NW' });
    h.game.key('ArrowLeft');
    await h.settle();
    expect(h.calls.slice(-2)).toEqual([
      { type: 'position', node: 0 },
      { type: 'legalActions', node: 0 },
    ]);
    expect([h.game.browsing.value, h.game.tree.value.current]).toEqual([
      'Looking at the start of the game.',
      0,
    ]);
    h.game.key('ArrowRight');
    expect([h.game.browsing.value, h.game.tree.value.current]).toEqual([null, null]);
    await h.game.select(0);
    expect(h.game.tree.value.current).toBe(0);
  });

  it('drops a position that comes back after the board has moved on', async () => {
    const h = await afterTurn23();
    const release = h.hold('position');
    const looking = h.game.select(0);
    h.game.back();
    release(q39View);
    await looking;
    expect([h.game.browsing.value, h.game.tree.value.current]).toEqual([null, 1]);
  });

  it('commits at once with instant moves, and hides End turn', async () => {
    const h = fakeGame({ ...DEFAULTS, instant: true });
    await h.game.start(Q39);
    await h.send(viewed(q39View));
    expect(h.game.controls.value.endTurn.shown).toBe(false);
    h.game.tap({ kind: 'piece', piece: 5 });
    h.game.tap({ kind: 'kite', action: 'g5-h6:N' });
    expect(h.calls.at(-1)).toEqual({ type: 'submitAction', action: 'g5-h6:N' });
  });
});

describe('a game against Diogenes (M3)', () => {
  it("starts with the human's side, a fresh seed and Diogenes' strength", async () => {
    const h = fakeGame();
    await h.game.startComputer('S', 10_000);
    expect(h.calls).toEqual([
      {
        type: 'newGame',
        config: { date: '2026-09-26', computer: { human: 'S', seed: 12345, simulations: 10_000 } },
      },
    ]);
    expect(h.game.opponent.value).toEqual({ human: 'S', simulations: 10_000 });
    await h.game.start();
    expect(h.game.opponent.value).toBeNull();
  });

  it("takes no input on Diogenes' turn, and says it is thinking", async () => {
    const h = fakeGame();
    await h.game.startComputer('A', 10_000);
    await h.send(viewed({ ...q39Next, you: 'A' }));
    expect(h.calls.map((c) => c.type)).toEqual(['newGame']);
    expect(h.game.status.value).toBe('Diogenes is thinking.');
    h.game.tap({ kind: 'piece', piece: 6 });
    h.game.key('Enter');
    expect(h.game.scene.value?.kites).toEqual([]);
    expect(h.calls.map((c) => c.type)).toEqual(['newGame']);
    expect(h.game.controls.value.endTurn.shown).toBe(false);
    expect(h.game.controls.value.undo.shown).toBe(false);
  });

  it("opens the human's own move window as in a local game", async () => {
    const h = fakeGame();
    await h.game.startComputer('A', 10_000);
    await h.send(viewed({ ...q39View, you: 'A' }));
    expect(h.calls.at(-1)).toEqual({ type: 'legalActions' });
    expect(h.game.status.value).toBe('Athens’ move. Tap one of your hoplites.');
    h.game.tap({ kind: 'piece', piece: 5 });
    expect(h.game.scene.value?.kites).toHaveLength(21);
  });

  it('lets the human pick for their own side only, then waits for Diogenes', async () => {
    const h = fakeGame();
    await h.game.startComputer('A', 10_000);
    await h.send(viewed({ ...q39Assign, you: 'A' }));
    expect(h.game.status.value).toMatch(/^Athens assigns attacks\./);
    await h.send(viewed({ ...q39Locked, you: 'A' }));
    expect(h.game.status.value).toBe('Diogenes is choosing its targets.');
    expect(h.game.controls.value.lock.shown).toBe(false);
  });

  it('lets the human look back at a live game, but not branch from it', async () => {
    const h = fakeGame();
    await h.game.startComputer('A', 10_000);
    await h.send(viewed({ ...q39Next, you: 'A' }));
    await h.game.select(0);
    expect(h.game.browsing.value).toBe('Looking at the start of the game.');
    h.game.tap({ kind: 'piece', piece: 5 });
    await h.settle();
    expect(h.game.scene.value?.kites).toEqual([]);
    expect(h.calls.some((c) => c.type === 'preview')).toBe(false);
  });
});
