import { describe, expect, it } from 'vitest';

import { NO_ORDERS, type Orders, nextOrders } from './orders';

const G5 = 5;
const selected: Orders = { selected: G5, pending: null, hover: null };
const pending: Orders = { selected: G5, pending: 'g5-g6:NW', hover: null };

// The transitions of scheme B (design-m2-m3 section 4.2, W3), each with its exact effect.
describe('giving orders (W3)', () => {
  it('selects a hoplite, and deselects it on a second tap', () => {
    expect(nextOrders(NO_ORDERS, { kind: 'piece', piece: G5, own: true }, false)).toEqual({
      orders: selected,
      submit: null,
    });
    expect(nextOrders(pending, { kind: 'piece', piece: G5, own: true }, false)).toEqual({
      orders: NO_ORDERS,
      submit: null,
    });
    expect(nextOrders(pending, { kind: 'piece', piece: 4, own: true }, false).orders).toEqual({
      selected: 4,
      pending: null,
      hover: null,
    });
  });

  it('makes a move pending on a corner tap, and commits it at once in instant mode', () => {
    const tap = { kind: 'kite', action: 'g5-g6:NW' } as const;
    const hovering: Orders = { ...selected, hover: 'g5-h6:N' };
    expect(nextOrders(hovering, tap, false)).toEqual({ orders: pending, submit: null });
    expect(nextOrders(selected, tap, true)).toEqual({ orders: pending, submit: 'g5-g6:NW' });
  });

  it('commits the pending move on End turn or Enter, and nothing without one', () => {
    expect(nextOrders(pending, { kind: 'submit' }, false)).toEqual({
      orders: pending,
      submit: 'g5-g6:NW',
    });
    expect(nextOrders(selected, { kind: 'submit' }, false)).toEqual({
      orders: selected,
      submit: null,
    });
  });

  it('ignores a legal tile away from its corners, and the ghost', () => {
    expect(nextOrders(pending, { kind: 'tile', legal: true }, false)).toEqual({
      orders: pending,
      submit: null,
    });
    expect(nextOrders(pending, { kind: 'ghost' }, false)).toEqual({
      orders: pending,
      submit: null,
    });
  });

  it('clears on another tile, empty space, an enemy or Esc', () => {
    for (const input of [
      { kind: 'tile', legal: false },
      { kind: 'empty' },
      { kind: 'piece', piece: 9, own: false },
      { kind: 'escape' },
    ] as const) {
      expect(nextOrders(pending, input, false)).toEqual({ orders: NO_ORDERS, submit: null });
    }
  });

  it('previews the corner under the mouse', () => {
    expect(nextOrders(selected, { kind: 'hover', action: 'g5-h6:N' }, false).orders.hover).toBe(
      'g5-h6:N',
    );
    expect(
      nextOrders({ ...selected, hover: 'g5-h6:N' }, { kind: 'hover', action: null }, false).orders,
    ).toEqual(selected);
  });
});
