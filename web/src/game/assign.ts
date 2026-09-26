// Assigning attacks (spec 9.5): the first striker still to assign is selected; tapping one of its two
// targets assigns it and selects the next; tapping another of the side's strikers switches to it; Esc
// clears the selection; Lock in sends the picks once every striker has one. A pure reducer: the Game
// screen turns taps into inputs and sends what it returns.

import type { Pair, Preview, Side, View } from '../protocol/types';

export interface Assigning {
  readonly side: Side;
  /** The side's strikers with two targets, in the authority's order, each with its targets. */
  readonly strikers: readonly {
    readonly striker: number;
    readonly targets: readonly [number, number];
  }[];
  /** Each assigned striker's target. */
  readonly picks: ReadonlyMap<number, number>;
  /** The striker whose targets are ringed. */
  readonly selected: number | null;
}

export type AssignInput =
  | { readonly kind: 'piece'; readonly piece: number }
  | { readonly kind: 'escape' }
  | { readonly kind: 'lock' };

export interface AssignStep {
  readonly state: Assigning;
  /** The picks to lock in, if the input locks them. */
  readonly submit: { readonly side: Side; readonly pairs: readonly Pair[] } | null;
}

/** The side's first striker without a target. */
const firstUnassigned = (strikers: Assigning['strikers'], picks: ReadonlyMap<number, number>) =>
  strikers.find((s) => !picks.has(s.striker))?.striker ?? null;

/** `side`'s choices in `combat`, with its first striker selected. */
export function startAssigning(combat: Preview, side: Side): Assigning {
  const sides = new Map(combat.pieces.map((p) => [p.id, p.side]));
  const strikers = combat.options
    .filter((o) => sides.get(o.striker) === side)
    .map((o) => ({
      striker: o.striker,
      targets: [o.targets[0].defender, o.targets[1].defender] as const,
    }));
  return { side, strikers, picks: new Map(), selected: firstUnassigned(strikers, new Map()) };
}

/** Whether every striker has a target, so the picks can be locked in. */
export const complete = (a: Assigning): boolean => a.strikers.every((s) => a.picks.has(s.striker));

/** The choices after `input`. */
export function nextAssigning(state: Assigning, input: AssignInput): AssignStep {
  const stay: AssignStep = { state, submit: null };
  switch (input.kind) {
    case 'piece': {
      if (state.strikers.some((s) => s.striker === input.piece)) {
        return { state: { ...state, selected: input.piece }, submit: null };
      }
      const current = state.strikers.find((s) => s.striker === state.selected);
      if (!current?.targets.includes(input.piece)) return stay;
      const picks = new Map(state.picks).set(current.striker, input.piece);
      return {
        state: { ...state, picks, selected: firstUnassigned(state.strikers, picks) },
        submit: null,
      };
    }
    case 'escape':
      return { state: { ...state, selected: null }, submit: null };
    case 'lock': {
      if (!complete(state)) return stay;
      const pairs = state.strikers.flatMap((s): Pair[] => {
        const target = state.picks.get(s.striker);
        return target === undefined ? [] : [[s.striker, target]];
      });
      return { state, submit: { side: state.side, pairs } };
    }
  }
}

const at = (side: Side): 0 | 1 => (side === 'A' ? 0 : 1);

/** The side that chooses now: the one that still owes picks. In a local game, where one screen serves
 * both, the side that moved chooses first (spec 9.5). */
export function whoAssigns(view: View): Side | null {
  if (view.stage.kind !== 'assign') return null;
  const { owes, locked } = view.stage;
  const mover = view.toAct;
  const order: Side[] = view.you === 'both' ? [mover, mover === 'A' ? 'S' : 'A'] : [view.you];
  return order.find((side) => owes[at(side)] && !locked[at(side)]) ?? null;
}

/** Every pick to draw: those locked in that this viewer may see, and those being chosen. */
export function picksOnBoard(view: View, assigning: Assigning | null): ReadonlyMap<number, number> {
  const picks = new Map<number, number>();
  if (view.stage.kind === 'assign') {
    for (const commit of view.stage.commits) for (const [s, t] of commit ?? []) picks.set(s, t);
  }
  for (const [s, t] of assigning?.picks ?? []) picks.set(s, t);
  return picks;
}
