// Checks what arrives at the authority's worker before anything reaches the module.

import type { Request } from './types';

const isRecord = (x: unknown): x is Record<string, unknown> =>
  typeof x === 'object' && x !== null && !Array.isArray(x);

/** A request id: a whole number the reply can echo exactly. */
const isId = (x: unknown): boolean => Number.isSafeInteger(x) && (x as number) >= 0;

/** A piece id as the module takes it: a whole number that fits in 32 bits. */
const isPieceId = (x: unknown): boolean =>
  Number.isInteger(x) && (x as number) >= 0 && (x as number) <= 0xffff_ffff;

const isPair = (x: unknown): boolean => Array.isArray(x) && x.length === 2 && x.every(isPieceId);

const isPairs = (x: unknown): boolean => Array.isArray(x) && x.every(isPair);

/** A position of the move tree, as the module numbers it: a whole number that fits in 32 bits. */
const isNode = isPieceId;

/** A game against the computer's setup, by kind: the module itself refuses a seed or a budget out of
 * range. */
const isComputer = (x: unknown): boolean =>
  isRecord(x) &&
  (x.human === 'A' || x.human === 'S') &&
  typeof x.seed === 'number' &&
  isPieceId(x.simulations);

/** The id a reply to `message` carries: its own when it has a usable one, otherwise -1. */
export const replyId = (message: unknown): number =>
  isRecord(message) && isId(message.id) ? (message.id as number) : -1;

/** Whether a message is a well-formed request. */
export function isRequest(message: unknown): message is Request {
  if (!isRecord(message) || !isId(message.id)) return false;
  switch (message.type) {
    case 'newGame': {
      const config = message.config;
      return (
        isRecord(config) &&
        typeof config.date === 'string' &&
        (config.position === undefined || typeof config.position === 'string') &&
        (config.computer === undefined || isComputer(config.computer))
      );
    }
    case 'preview':
      return (
        typeof message.action === 'string' && (message.node === undefined || isNode(message.node))
      );
    case 'submitAction':
      return typeof message.action === 'string';
    case 'legalActions':
      return message.node === undefined || isNode(message.node);
    case 'position':
      return isNode(message.node);
    case 'explore':
      return (
        isNode(message.node) &&
        typeof message.action === 'string' &&
        Array.isArray(message.pairs) &&
        message.pairs.length === 2 &&
        message.pairs.every(isPairs)
      );
    case 'submitAssignment':
      return (message.side === 'A' || message.side === 'S') && isPairs(message.pairs);
    case 'presentationDone':
    case 'undo':
    case 'exportRecord':
      return true;
    default:
      return false;
  }
}
