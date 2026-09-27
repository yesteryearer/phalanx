// The real module from web/pkg, answering through the worker's own host (design-m2-m3 section 3.4, X4).
// Each answer is kept as a fixture typed with the protocol's types, so the compiler checks that the
// module's output fits them, and the interface's tests draw from exactly what the module says. The
// crate's own tests pin the same JSON by hand.

import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';

import init, { Phalanx } from '../../pkg/phalanx.js';
import { answer, waker } from '../../src/authority/host';
import type { AuthorityEvent, Call, FromAuthority, View } from '../../src/protocol/types';

const DATE = '2026-09-26';
/** The worked example (spec 3.9), Athens to move. */
const Q39 =
  'A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3';

beforeAll(async () => {
  const wasm = readFileSync(new URL('../../pkg/phalanx_bg.wasm', import.meta.url));
  await init({ module_or_path: wasm });
});

/** A fresh authority whose calls succeed: each gives its reply's value and the events after it. */
function authority(): (call: Call) => { value: unknown; events: AuthorityEvent[] } {
  const phalanx = new Phalanx();
  let id = 0;
  return (call) => {
    const [reply, ...events] = answer(phalanx, { ...call, id: id++ });
    if (!reply || !('re' in reply) || !('ok' in reply)) throw new Error(JSON.stringify(reply));
    return { value: reply.ok, events: events as AuthorityEvent[] };
  };
}

/** The view among a call's events. */
function viewIn(events: readonly AuthorityEvent[]): View {
  const event = events.find((e) => e.type === 'view');
  if (event?.type !== 'view') throw new Error('no view');
  return event.view;
}

/** A fixture: `value` as the default export of a module, checked against the protocol type `type`. */
function fixture(type: string, value: unknown): string {
  const name = /[A-Z]\w+/.exec(type)?.[0] ?? type;
  return [
    '// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`',
    '// rewrites it after a deliberate change. The protocol type checks it at compile time.',
    `import type { ${name} } from '../../src/protocol/types';`,
    '',
    `export default ${JSON.stringify(value, null, 2)} as const satisfies ${type};`,
    '',
  ].join('\n');
}

const file = (name: string): string => `../fixtures/${name}.ts`;

describe('the real authority, through the worker host (X4)', () => {
  it('starts a local test game with the start position and its 221 actions', async () => {
    const send = authority();
    const started = send({ type: 'newGame', config: { date: DATE } });
    expect(started.value).toBeNull();
    await expect(fixture('View', viewIn(started.events))).toMatchFileSnapshot(file('start.view'));
    const actions = send({ type: 'legalActions' }).value as unknown[];
    expect(actions.length).toBe(221);
    await expect(fixture('readonly LegalAction[]', actions)).toMatchFileSnapshot(
      file('start.actions'),
    );
    const quiet = send({ type: 'submitAction', action: 'c2-c3:N' }).events;
    expect(quiet.map((e) => e.type)).toEqual(['played', 'reveal', 'view']);
    await expect(fixture('readonly AuthorityEvent[]', quiet)).toMatchFileSnapshot(
      file('quiet.events'),
    );
  });

  it('plays the worked example from its preview to its reveal', async () => {
    const send = authority();
    const started = send({ type: 'newGame', config: { date: DATE, position: Q39 } });
    await expect(fixture('View', viewIn(started.events))).toMatchFileSnapshot(file('q39.view'));
    const actions = send({ type: 'legalActions' }).value as unknown[];
    expect(actions.length).toBe(98);
    await expect(fixture('readonly LegalAction[]', actions)).toMatchFileSnapshot(
      file('q39.actions'),
    );
    const preview = send({ type: 'preview', action: 'g5-g6:NW' }).value;
    await expect(fixture('Preview', preview)).toMatchFileSnapshot(file('q39.preview'));

    const played = send({ type: 'submitAction', action: 'g5-g6:NW' }).events;
    await expect(fixture('readonly AuthorityEvent[]', played)).toMatchFileSnapshot(
      file('q39.played'),
    );
    const assign = viewIn(send({ type: 'presentationDone' }).events);
    await expect(fixture('View', assign)).toMatchFileSnapshot(file('q39.assign'));
    const locked = viewIn(send({ type: 'submitAssignment', side: 'A', pairs: [[5, 9]] }).events);
    await expect(fixture('View', locked)).toMatchFileSnapshot(file('q39.locked'));
    const revealed = send({ type: 'submitAssignment', side: 'S', pairs: [[6, 4]] }).events;
    await expect(fixture('readonly AuthorityEvent[]', revealed)).toMatchFileSnapshot(
      file('q39.reveal'),
    );
  });

  it('looks back at any position of the game, and branches from one', async () => {
    const send = authority();
    send({ type: 'newGame', config: { date: DATE, position: Q39 } });
    send({ type: 'submitAction', action: 'g5-g6:NW' });
    send({ type: 'presentationDone' });
    send({ type: 'submitAssignment', side: 'A', pairs: [[5, 9]] });
    send({ type: 'submitAssignment', side: 'S', pairs: [[6, 4]] });
    const next = viewIn(send({ type: 'presentationDone' }).events);
    await expect(fixture('View', next)).toMatchFileSnapshot(file('q39.next'));
    const start = send({ type: 'position', node: 0 }).value;
    await expect(fixture('Position', start)).toMatchFileSnapshot(file('q39.position'));
    // g6 strikes g7 and e5 strikes d4 instead: a second branch from the start, after the game's own.
    const explored = send({
      type: 'explore',
      node: 0,
      action: 'g5-g6:NW',
      pairs: [[[5, 10]], [[6, 3]]],
    });
    expect(explored.value).toBe(2);
    await expect(fixture('View', viewIn(explored.events))).toMatchFileSnapshot(
      file('q39.explored'),
    );
  });

  it('ends a game with its result after the final view', async () => {
    const send = authority();
    send({ type: 'newGame', config: { date: DATE, position: 'A M 7 0-0 AHe6N4 SHe5S2' } });
    const events = send({ type: 'submitAction', action: 'e6:S' }).events;
    await expect(fixture('readonly AuthorityEvent[]', events)).toMatchFileSnapshot(
      file('over.events'),
    );
  });

  it('plays against Diogenes: the human sees their own side, and the waker lets Diogenes move', () => {
    const phalanx = new Phalanx();
    const computer = { human: 'S', seed: 42, simulations: 200 } as const;
    const [reply, ...events] = answer(phalanx, {
      id: 0,
      type: 'newGame',
      config: { date: DATE, computer },
    });
    expect(reply).toEqual({ re: 0, ok: null });
    expect(viewIn(events as AuthorityEvent[]).you).toBe('S');
    expect(phalanx.nextWake()).toBe(0);
    const posted: FromAuthority[] = [];
    let fire = (): void => undefined;
    const timers = {
      now: () => 0,
      setTimeout: (run: () => void) => {
        fire = run;
        return 1;
      },
      clearTimeout: () => undefined,
    };
    waker(phalanx, (m) => posted.push(m), timers)();
    fire();
    expect(posted.map((m) => ('type' in m ? m.type : 'reply'))).toEqual([
      'played',
      'reveal',
      'view',
    ]);
    expect(Number.isNaN(phalanx.nextWake())).toBe(true);
    const [refused] = answer(phalanx, { id: 1, type: 'submitAction', action: 'c2-c3:N' });
    expect(refused).toEqual({
      re: 1,
      err: { code: 'wrong-stage', message: 'the game is not at a stage that accepts this request' },
    });
  });

  it("refuses with the module's codes, and the host's for a malformed request", () => {
    const phalanx = new Phalanx();
    expect(answer(phalanx, { id: 0, type: 'undo' })).toEqual([
      { re: 0, err: { code: 'no-game', message: 'no game has started' } },
    ]);
    expect(answer(phalanx, { id: 4, type: 'submitAssignment', side: 'X', pairs: [] })).toEqual([
      { re: 4, err: { code: 'bad-request', message: 'not a well-formed request' } },
    ]);
    // What gets past the host, the module still checks.
    phalanx.newGame(DATE);
    expect(JSON.parse(phalanx.submitAssignment('X', new Uint32Array()))).toEqual({
      err: { code: 'bad-request', message: '"X" is not a side' },
      events: [],
    } satisfies Omit<Extract<FromAuthority, { err: unknown }>, 're'> & { events: [] });
  });
});
