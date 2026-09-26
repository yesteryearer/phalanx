import { describe, expect, it } from 'vitest';

import type { AuthorityEvent, FromAuthority, Request } from '../protocol/types';
import { AuthorityRefusal, type Port, connect } from './client';

/** A fake worker port: it keeps what the client posts, and delivers what the test sends back. */
function fakePort(): Port & {
  sent: Request[];
  deliver: (message: FromAuthority) => void;
  fail: () => void;
} {
  const port = {
    sent: [] as Request[],
    onmessage: null as Port['onmessage'],
    onerror: null as Port['onerror'],
    postMessage(message: Request) {
      port.sent.push(message);
    },
    deliver(message: FromAuthority) {
      port.onmessage?.({ data: message } as MessageEvent<FromAuthority>);
    },
    fail() {
      // Node has no ErrorEvent; the client reads nothing from the event.
      port.onerror?.(new Event('error') as ErrorEvent);
    },
  };
  return port;
}

const OVER = { type: 'gameOver', result: 'D', reason: 'round-limit' } as const;
const ignore = (): void => undefined;

describe('the authority client (W8)', () => {
  it('numbers each call and settles it with the reply that names it', async () => {
    const port = fakePort();
    const client = connect(port, ignore, ignore);
    const record = client.call({ type: 'exportRecord' });
    const actions = client.call({ type: 'legalActions' });
    expect(port.sent).toEqual([
      { type: 'exportRecord', id: 0 },
      { type: 'legalActions', id: 1 },
    ]);
    port.deliver({ re: 1, ok: [] });
    port.deliver({ re: 7, ok: 'nobody asked' });
    port.deliver({ re: 0, ok: '[Game "Phalanx"]\n' });
    await expect(record).resolves.toBe('[Game "Phalanx"]\n');
    await expect(actions).resolves.toEqual([]);
  });

  it("rejects the refused call with the authority's code, and only that call", async () => {
    const port = fakePort();
    const client = connect(port, ignore, ignore);
    const undo = client.call({ type: 'undo' });
    const done = client.call({ type: 'presentationDone' });
    port.deliver({
      re: 0,
      err: { code: 'nothing-to-undo', message: 'there is no action to take back' },
    });
    port.deliver({ re: 1, ok: null });
    const refusal = await undo.catch((e: unknown) => e);
    expect(refusal).toBeInstanceOf(AuthorityRefusal);
    expect(refusal).toMatchObject({
      code: 'nothing-to-undo',
      message: 'there is no action to take back',
    });
    await expect(done).resolves.toBeNull();
  });

  it('streams every event to the listener in the order it arrives', () => {
    const port = fakePort();
    const events: AuthorityEvent[] = [];
    connect(port, (e) => events.push(e), ignore);
    const played = {
      type: 'played',
      side: 'A',
      action: 'e6:S',
      piece: 0,
      board: { pieces: [], walls: [], supports: [] },
    } as const;
    port.deliver(played);
    port.deliver({ re: 0, ok: null });
    port.deliver(OVER);
    expect(events).toEqual([played, OVER]);
  });

  it('times each round trip, when asked, from the call to its reply (spec 11.5)', async () => {
    const port = fakePort();
    let now = 10;
    const measured: [string, number, number][] = [];
    const timer = {
      now: () => now,
      measure: (name: string, start: number, end: number) => measured.push([name, start, end]),
    };
    const client = connect(port, ignore, ignore, timer);
    const actions = client.call({ type: 'legalActions' });
    now = 12;
    const undo = client.call({ type: 'undo' });
    now = 15;
    port.deliver({ re: 1, err: { code: 'nothing-to-undo', message: 'there is none' } });
    now = 16.5;
    port.deliver({ re: 0, ok: [] });
    port.deliver({ re: 7, ok: null });
    await Promise.allSettled([actions, undo]);
    expect(measured).toEqual([
      ['authority:undo', 12, 15],
      ['authority:legalActions', 10, 16.5],
    ]);
  });

  it('fails every waiting call when the worker fails, and every call after', async () => {
    const port = fakePort();
    let failures = 0;
    const client = connect(port, ignore, () => failures++);
    const waiting = client.call({ type: 'legalActions' });
    expect(client.failed).toBe(false);
    port.fail();
    port.fail();
    expect([client.failed, failures]).toEqual([true, 1]);
    await expect(waiting).rejects.toThrow('the authority stopped working');
    await expect(client.call({ type: 'undo' })).rejects.toThrow('the authority stopped working');
    expect(port.sent).toHaveLength(1);
  });
});
