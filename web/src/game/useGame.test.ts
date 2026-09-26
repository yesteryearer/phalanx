import { describe, expect, it } from 'vitest';

import q39Actions from '../../tests/fixtures/q39.actions';
import q39Assign from '../../tests/fixtures/q39.assign';
import q39Locked from '../../tests/fixtures/q39.locked';
import q39Played from '../../tests/fixtures/q39.played';
import q39Preview from '../../tests/fixtures/q39.preview';
import q39Reveal from '../../tests/fixtures/q39.reveal';
import q39View from '../../tests/fixtures/q39.view';
import startActions from '../../tests/fixtures/start.actions';
import startView from '../../tests/fixtures/start.view';
import { AuthorityRefusal } from '../authority/client';
import type { AuthorityEvent, Call, View } from '../protocol/types';
import { DEFAULTS, type Settings } from '../settings/settings';
import { type GameDeps, useGame } from './useGame';

const Q39 =
  'A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3';
const viewed = (view: View): AuthorityEvent => ({ type: 'view', view });

/** A game against a scripted authority on a fake clock. */
function harness(settings: Settings = DEFAULTS) {
  const calls: Call[] = [];
  const answers: Partial<Record<Call['type'], unknown>> = {
    newGame: null,
    legalActions: q39Actions,
    preview: q39Preview,
    submitAction: null,
    submitAssignment: null,
    presentationDone: null,
    undo: null,
    exportRecord: '[Game "Phalanx"]\n',
  };
  let now = 0;
  let frames: (() => void)[] = [];
  let emit: (event: AuthorityEvent) => void = () => undefined;
  let fail: () => void = () => undefined;
  let refuse: Call['type'] | null = null;
  const held = new Map<Call['type'], (value: unknown) => void>();
  let holding: Call['type'] | null = null;
  const deps: GameDeps = {
    connect: (onEvent, onFailure) => {
      emit = onEvent;
      fail = onFailure;
      return {
        call: (call) => {
          calls.push(call);
          if (call.type === refuse) {
            return Promise.reject(new AuthorityRefusal('wrong-stage', 'not now'));
          }
          if (call.type === holding) {
            holding = null;
            return new Promise((resolve) => held.set(call.type, resolve)) as never;
          }
          return Promise.resolve(answers[call.type]) as never;
        },
      };
    },
    clock: { now: () => now, frame: (run) => frames.push(run) },
    settings: () => settings,
    reduced: () => false,
    today: () => '2026-09-26',
  };
  const game = useGame(deps);
  /** Lets the replies already sent arrive. */
  const settle = async (): Promise<void> => {
    for (let i = 0; i < 5; i++) await Promise.resolve();
  };
  const at = async (t: number): Promise<void> => {
    now = t;
    const run = frames;
    frames = [];
    for (const f of run) f();
    await settle();
  };
  return {
    game,
    calls,
    settle,
    at,
    send: async (...events: AuthorityEvent[]) => {
      for (const e of events) emit(e);
      await settle();
    },
    fail: () => {
      fail();
    },
    refuse: (type: Call['type'] | null) => (refuse = type),
    /** Holds the next reply to a call of `type` until the returned function sends it. */
    hold: (type: Call['type']) => {
      holding = type;
      return (value: unknown) => held.get(type)?.(value);
    },
  };
}

describe('the game controller (W12)', () => {
  it('starts a local test game, and asks for the legal actions when a move window opens', async () => {
    const h = harness();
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
    });
    expect(h.game.phases.value).toEqual(['now', '', '', '', '', '']);
  });

  it('selects, previews and commits a move by taps and Enter (spec 9.4)', async () => {
    const h = harness();
    await h.game.start(Q39);
    await h.send(viewed(q39View));
    h.game.tap({ kind: 'piece', piece: 5 });
    expect(h.game.scene.value?.kites).toHaveLength(21);
    expect(h.game.controls.value.cancel.enabled).toBe(true);
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
    await h.settle();
    expect(h.calls.at(-1)).toEqual({ type: 'preview', action: 'g5-g6:NW' });
    expect(h.game.scene.value?.badges.map((b) => b.text)).toEqual(['0', '0', '2', '0–1', '0', '0']);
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
    const h = harness();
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
    // The reveal arrived at 250: Damage from 1550, Fallen from 3050, done at 4250.
    await h.at(1600);
    expect(h.game.status.value).toBe(
      'Every strike lands at the same moment. Health drops by the number shown.',
    );
    await h.at(3100);
    expect(h.game.status.value).toBe('One hoplite has reached 0 health and is removed.');
    await h.at(4249);
    expect(h.calls.filter((c) => c.type === 'presentationDone')).toHaveLength(1);
    await h.at(4250);
    expect(h.calls.filter((c) => c.type === 'presentationDone')).toHaveLength(2);
  });

  it('takes a move back, shows the end of the game, and copies the record', async () => {
    const h = harness();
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
    const h = harness();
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
    const h = harness();
    await h.game.start(Q39);
    await h.send(viewed(q39View));
    h.game.tap({ kind: 'piece', piece: 5 });
    const release = h.hold('preview');
    h.game.tap({ kind: 'kite', action: 'g5-g6:NW' });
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
    const h = harness();
    await h.game.start(Q39);
    const release = h.hold('legalActions');
    await h.send(viewed(q39View));
    await h.send(viewed({ ...q39View }));
    release(startActions);
    await h.settle();
    h.game.tap({ kind: 'piece', piece: 5 });
    expect(h.game.scene.value?.kites).toHaveLength(21);
  });

  it('commits at once with instant moves, and hides End turn', async () => {
    const h = harness({ ...DEFAULTS, instant: true });
    await h.game.start(Q39);
    await h.send(viewed(q39View));
    expect(h.game.controls.value.endTurn.shown).toBe(false);
    h.game.tap({ kind: 'piece', piece: 5 });
    h.game.tap({ kind: 'kite', action: 'g5-h6:N' });
    expect(h.calls.at(-1)).toEqual({ type: 'submitAction', action: 'g5-h6:N' });
  });
});
