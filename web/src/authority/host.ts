// The worker's side of the protocol (design-m2-m3 section 3.3): each message is checked, answered by the
// matching export of the module, and followed by the events it caused, in order.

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

function call(authority: Exports, request: Request): string {
  switch (request.type) {
    case 'newGame':
      return authority.newGame(request.config.date, request.config.position ?? null);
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
