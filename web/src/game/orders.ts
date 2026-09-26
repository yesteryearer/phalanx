// Giving orders, scheme B (spec 9.4, the owner's choice): tap a hoplite, then the corner of a tile it should
// step to and face; End turn or Enter commits. A pure reducer: the Game screen turns taps into inputs and
// sends what it returns to submit.

export interface Orders {
  /** The id of the selected hoplite. */
  readonly selected: number | null;
  /** The notation of the action waiting for End turn. */
  readonly pending: string | null;
  /** The notation of the action under the mouse, previewed while it hovers. */
  readonly hover: string | null;
}

export type Input =
  | { readonly kind: 'piece'; readonly piece: number; readonly own: boolean }
  | { readonly kind: 'kite'; readonly action: string }
  | { readonly kind: 'tile'; readonly legal: boolean }
  | { readonly kind: 'ghost' }
  | { readonly kind: 'empty' }
  | { readonly kind: 'escape' }
  | { readonly kind: 'submit' }
  | { readonly kind: 'hover'; readonly action: string | null };

export interface Step {
  readonly orders: Orders;
  /** The action to submit, if the input commits one. */
  readonly submit: string | null;
}

export const NO_ORDERS: Orders = { selected: null, pending: null, hover: null };

const stay = (orders: Orders): Step => ({ orders, submit: null });

/** The orders after `input`. With `instant` on, tapping a corner commits the move at once. */
export function nextOrders(orders: Orders, input: Input, instant: boolean): Step {
  switch (input.kind) {
    case 'piece':
      if (!input.own || orders.selected === input.piece) return stay(NO_ORDERS);
      return stay({ ...NO_ORDERS, selected: input.piece });
    case 'kite': {
      const pending = { ...orders, pending: input.action, hover: null };
      return { orders: pending, submit: instant ? input.action : null };
    }
    case 'tile':
      // A legal tile's sixths without a corner target do nothing; any other tile clears.
      return stay(input.legal ? orders : NO_ORDERS);
    case 'ghost':
      return stay(orders);
    case 'empty':
    case 'escape':
      return stay(NO_ORDERS);
    case 'submit':
      return { orders, submit: orders.pending };
    case 'hover':
      return stay({ ...orders, hover: input.action });
  }
}
