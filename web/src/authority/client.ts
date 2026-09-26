// The interface's side of the protocol (design-m2-m3 section 3.3): each call carries an id that its reply
// echoes, and events stream to one listener in the order the authority sent them.

import type {
  AuthorityEvent,
  Call,
  ErrorCode,
  FromAuthority,
  Replies,
  Request,
} from '../protocol/types';

/** The worker as the client uses it; a fake in tests. */
export interface Port {
  postMessage(message: Request): void;
  onmessage: ((event: MessageEvent<FromAuthority>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
}

/** A call the authority refused, with the protocol's code. */
export class AuthorityRefusal extends Error {
  constructor(
    readonly code: ErrorCode,
    message: string,
  ) {
    super(message);
    this.name = 'AuthorityRefusal';
  }
}

/** A clock, and where to record how long each call took from its sending to its reply: the browser's
 * performance timeline under `?perf=1` (spec 11.5). */
export interface Timer {
  now(): number;
  measure(name: string, start: number, end: number): void;
}

export interface Client {
  /** Sends a call. It resolves with the reply's value, or rejects with the authority's refusal. */
  call<C extends Call>(call: C): Promise<Replies[C['type']]>;
  /** Whether the authority has stopped working; no call is answered after that. */
  readonly failed: boolean;
}

/** A client talking through `port`, which gives each event to `onEvent` and says once if it fails. With
 * a `timer`, each call's round trip is measured as `authority:<type>`. */
export function connect(
  port: Port,
  onEvent: (event: AuthorityEvent) => void,
  onFailure: () => void,
  timer?: Timer,
): Client {
  const waiting = new Map<
    number,
    {
      type: Call['type'];
      start: number;
      settle: (value: unknown) => void;
      refuse: (e: Error) => void;
    }
  >();
  let next = 0;
  let failed = false;
  const stopped = (): Error => new Error('the authority stopped working');
  port.onmessage = ({ data }) => {
    if (!('re' in data)) {
      onEvent(data);
      return;
    }
    const call = waiting.get(data.re);
    if (!call) return;
    waiting.delete(data.re);
    timer?.measure(`authority:${call.type}`, call.start, timer.now());
    if ('err' in data) call.refuse(new AuthorityRefusal(data.err.code, data.err.message));
    else call.settle(data.ok);
  };
  port.onerror = () => {
    if (failed) return;
    failed = true;
    for (const call of waiting.values()) call.refuse(stopped());
    waiting.clear();
    onFailure();
  };
  return {
    get failed() {
      return failed;
    },
    call<C extends Call>(call: C) {
      if (failed) return Promise.reject(stopped());
      const id = next++;
      return new Promise<Replies[C['type']]>((settle, refuse) => {
        const start = timer?.now() ?? 0;
        waiting.set(id, {
          type: call.type,
          start,
          settle: settle as (value: unknown) => void,
          refuse,
        });
        port.postMessage({ ...call, id });
      });
    },
  };
}
