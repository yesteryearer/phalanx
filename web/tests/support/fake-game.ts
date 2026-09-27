// A game controller against a scripted authority on a fake clock, for the controller's and the screens'
// tests. Replies come from the fixtures the real module wrote; events are sent by the test.

import { AuthorityRefusal } from '../../src/authority/client';
import { type GameDeps, useGame } from '../../src/game/useGame';
import type { AuthorityEvent, Call, View } from '../../src/protocol/types';
import { DEFAULTS, type Settings } from '../../src/settings/settings';
import q39Actions from '../fixtures/q39.actions';
import q39Position from '../fixtures/q39.position';
import q39Preview from '../fixtures/q39.preview';

export const Q39 =
  'A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3';
export const viewed = (view: View): AuthorityEvent => ({ type: 'view', view });

/** A game against a scripted authority on a fake clock. */
export function fakeGame(settings: Settings = DEFAULTS) {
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
    position: q39Position,
    explore: 2,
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
    seed: () => 12345,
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
    /** Answers calls of `type` with `value` from now on. */
    answer: (type: Call['type'], value: unknown) => {
      answers[type] = value;
    },
    /** Holds the next reply to a call of `type` until the returned function sends it. */
    hold: (type: Call['type']) => {
      holding = type;
      return (value: unknown) => held.get(type)?.(value);
    },
  };
}
