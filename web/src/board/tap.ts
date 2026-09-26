// What a tap on the board landed on, read from the data attributes the board puts on its shapes: the
// same attributes that end-to-end tests select by.

export type Tap =
  | { readonly kind: 'kite'; readonly action: string }
  | { readonly kind: 'piece'; readonly piece: number }
  | { readonly kind: 'ghost' }
  | { readonly kind: 'tile'; readonly tile: string }
  | { readonly kind: 'empty' };

const TARGETS = '[data-kind], [data-action], [data-piece], [data-tile]';

/** The tap for an event on `target`: a corner target, the ghost, a hoplite, a tile, or empty space. */
export function tapOf(target: EventTarget | null): Tap {
  const el = target instanceof Element ? target.closest(TARGETS) : null;
  if (!(el instanceof SVGElement)) return { kind: 'empty' };
  const { kind, action, piece, tile } = el.dataset;
  if (kind === 'ghost') return { kind: 'ghost' };
  if (action !== undefined) return { kind: 'kite', action };
  if (piece !== undefined) return { kind: 'piece', piece: Number(piece) };
  if (tile !== undefined) return { kind: 'tile', tile };
  return { kind: 'empty' };
}
