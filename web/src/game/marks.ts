// A turn's marks (spec 5.4) for the move list: each hoplite that fell and the point scored, with the side
// each belongs to, so that the list can colour them.

import type { Side } from '../protocol/types';

/** A mark at the end of a turn's line: `xe5` for a hoplite that fell, `+A` for a point. */
export interface Mark {
  readonly text: string;
  /** Whose it is: the fallen hoplite's side, or the scorer's. */
  readonly side: Side;
}

/** A mark's notation: `x` and a tile, or `+` and a side. */
const MARK = /^(x[a-z]\d+|\+[AS])$/;

/** A turn's line split into the turn as played and its marks, each with its side. `fell` holds the sides
 * of the hoplites that fell, in the order the marks name them, as the engine sends them; a line whose
 * falls do not match them is left whole. */
export function splitMarks(line: string, fell: readonly Side[]): { turn: string; marks: Mark[] } {
  const words = line.split(' ');
  let at = words.length;
  while (at > 2 && MARK.test(words[at - 1] ?? '')) at -= 1;
  const tail = words.slice(at);
  const falls = tail.filter((word) => word.startsWith('x'));
  if (falls.length !== fell.length) return { turn: line, marks: [] };
  let next = 0;
  const marks = tail.map((text): Mark => {
    const side = text.startsWith('+') ? text.slice(1) : fell[next++];
    return { text, side: side === 'A' ? 'A' : 'S' };
  });
  return { turn: words.slice(0, at).join(' '), marks };
}
