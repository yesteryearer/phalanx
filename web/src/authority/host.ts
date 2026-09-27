// The worker's side of the protocol (design-m2-m3 section 3.3): each message is checked, answered by the
// matching export of the module, and followed by the events it caused, in order. Against the computer, one
// timer wakes the module whenever Diogenes owes a decision, and its events are posted in turn.

import { isRequest, replyId } from '../protocol/guards';
import type {
  AuthorityError,
  AuthorityEvent,
  FromAuthority,
  Pair,
  Request,
} from '../protocol/types';

/** The module's exports, as wasm-bindgen generates them from crates/phalanx-wasm into web/pkg. */
export interface Exports {
  newGame(date: string, position?: string | null): string;
  legalActions(node?: number | null): string;
  preview(action: string, node?: number | null): string;
  position(node: number): string;
  explore(node: number, action: string, athens: Uint32Array, sparta: Uint32Array): string;
  submitAction(action: string): string;
  submitAssignment(side: string, pairs: Uint32Array): string;
  presentationDone(): string;
  undo(): string;
  exportRecord(): string;
  newComputerGame(
    date: string,
    human: string,
    seed: number,
    simulations: number,
    position?: string | null,
  ): string;
  /** When the computer is next due to decide, in the time source's milliseconds: NaN when it owes
   * nothing. */
  nextWake(): number;
  /** Lets the computer make the decision it owes; its events follow as for any request. */
  wake(): string;
}

/** The worker's timers and clock; fakes in tests. */
export interface Timers {
  now(): number;
  setTimeout(run: () => void, ms: number): number;
  clearTimeout(timer: number): void;
}

/** One export's JSON text (Out::json in crates/phalanx-wasm): the reply, then the events. */
type Out = ({ readonly ok: unknown } | { readonly err: AuthorityError }) & {
  readonly events: readonly AuthorityEvent[];
};

const BAD_REQUEST: AuthorityError = { code: 'bad-request', message: 'not a well-formed request' };

/** What the module says to one message: the reply, then each event it caused. */
export function answer(authority: Exports, message: unknown): FromAuthority[] {
  if (!isRequest(message)) return [{ re: replyId(message), err: BAD_REQUEST }];
  const out = JSON.parse(call(authority, message)) as Out;
  const reply = 'err' in out ? { re: message.id, err: out.err } : { re: message.id, ok: out.ok };
  return [reply, ...out.events];
}

/** Keeps one timer set for the module's next wake (design-m2-m3 section 3.3). The returned function is
 * called after every request: it clears the timer, and sets it again for `nextWake` when the computer
 * owes a decision. When it fires, the computer decides, its events are posted, and it sets itself
 * again. Nothing polls. */
export function waker(
  authority: Exports,
  post: (message: FromAuthority) => void,
  timers: Timers,
): () => void {
  let timer: number | null = null;
  const arm = (): void => {
    if (timer !== null) timers.clearTimeout(timer);
    timer = null;
    const at = authority.nextWake();
    if (Number.isNaN(at)) return;
    timer = timers.setTimeout(
      () => {
        timer = null;
        const out = JSON.parse(authority.wake()) as Out;
        for (const event of out.events) post(event);
        arm();
      },
      Math.max(0, at - timers.now()),
    );
  };
  return arm;
}

function call(authority: Exports, request: Request): string {
  switch (request.type) {
    case 'newGame': {
      const { date, position, computer } = request.config;
      if (!computer) return authority.newGame(date, position ?? null);
      const { human, seed, simulations } = computer;
      return authority.newComputerGame(date, human, seed, simulations, position ?? null);
    }
    case 'legalActions':
      return authority.legalActions(request.node ?? null);
    case 'preview':
      return authority.preview(request.action, request.node ?? null);
    case 'position':
      return authority.position(request.node);
    case 'explore': {
      const [athens, sparta] = request.pairs;
      const flat = (pairs: readonly Pair[]) => Uint32Array.from(pairs.flat());
      return authority.explore(request.node, request.action, flat(athens), flat(sparta));
    }
    case 'submitAction':
      return authority.submitAction(request.action);
    case 'submitAssignment':
      return authority.submitAssignment(request.side, Uint32Array.from(request.pairs.flat()));
    case 'presentationDone':
      return authority.presentationDone();
    case 'undo':
      return authority.undo();
    case 'exportRecord':
      return authority.exportRecord();
  }
}
