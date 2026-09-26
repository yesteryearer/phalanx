import { describe, expect, it } from 'vitest';

import {
  S,
  arrow,
  badgeBox,
  center,
  chevronPoints,
  healthAt,
  hexPoints,
  kitePoints,
  link,
  n2,
  tileAt,
  tiles,
  viewBox,
  WEDGE,
} from './geometry';

// Every expected value is the prototype's own output for the same input (design-m2-m3 W1).
describe('the board is drawn where the prototype draws it', () => {
  it('lays out the 61 tiles in the same frame', () => {
    expect(tiles()).toHaveLength(61);
    expect(viewBox()).toBe('-275 -248 550.01 496');
    expect(center(1, 0).map(n2)).toEqual([58.89, 0]);
    expect(hexPoints([0, 0])).toBe('29.44,-17 29.44,17 0,34 -29.44,17 -29.44,-17 0,-34');
    expect(hexPoints([0, 0], S - 6)).toBe('24.25,-14 24.25,14 0,28 -24.25,14 -24.25,-14 0,-28');
  });

  it('draws a hoplite, its health and its corner targets the same way', () => {
    const e5 = center(0, 0);
    expect(WEDGE).toBe('M 23 0 L 8.04 6.75 L 8.04 -6.75 Z');
    expect(healthAt(e5)).toEqual([-11, 22.65]);
    expect(kitePoints(e5, 0)).toBe('0,0 -14.72,-25.5 0,-34 14.72,-25.5');
    expect(chevronPoints(e5, 0)).toBe('0,-29.24 -3.35,-21.16 3.35,-21.16');
  });

  it('places damage badges, strike arrows and wall links the same way', () => {
    expect(badgeBox(center(0, 0), '2')).toEqual({
      x: 6.7,
      y: -23.5,
      width: 16.6,
      height: 15,
      textX: 15,
      textY: -12.2,
    });
    expect(badgeBox(center(1, -1), '0–1').width).toBe(29.8);
    // e4 strikes e5, which strikes back, so the two arrows run 4.5 to either side of the line.
    expect(arrow(center(0, 1), center(0, 0), 4.5)).toEqual({
      x1: 25.59,
      y1: 35.33,
      x2: 14.65,
      y2: 16.37,
      head: '11.65,11.17 18.44,15.34 11.86,19.14',
    });
    // a2 and b2, side by side on rank 2 at y = 1.5 × 34 × 3.
    expect(link(center(-4, 3), center(-3, 3))).toEqual({
      x1: -136.22,
      y1: 153,
      x2: -99.33,
      y2: 153,
    });
  });

  it('names every tile in canonical order, and reads every name back', () => {
    const all = tiles();
    expect(all.slice(0, 5).map((t) => t.name)).toEqual(['a1', 'b1', 'c1', 'd1', 'e1']);
    expect(all[30]).toEqual({ q: 0, r: 0, name: 'e5' });
    expect(all[60]?.name).toBe('i9');
    for (const t of all) expect(tileAt(t.name)).toEqual({ q: t.q, r: t.r });
    for (const name of ['j5', 'a9', 'e0', 'e10', 'E5', 'e05']) expect(tileAt(name)).toBeNull();
  });
});
