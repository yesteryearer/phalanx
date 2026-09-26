import { describe, expect, it } from 'vitest';

import { center } from './geometry';
import { T_END, glyphMotion, sparkAt } from './jab';

const [d4, e4, e5, f6, g6] = [
  center(-1, 1),
  center(0, 1),
  center(0, 0),
  center(1, -1),
  center(2, -1),
];
const N = 0;
const S = 3;

// Every expected value is the prototype's own frame for the same moment (design-m2-m3 W7).
describe('the strike (W7)', () => {
  it("swings the striker's spear onto its target, jabs, holds, and draws back", () => {
    const d4e5 = { from: d4, to: e5 };
    expect(glyphMotion(70, N, d4e5, [])).toEqual({
      lunge: 'translate(3.94 -6.82)',
      aim: 'rotate(296.25)',
    });
    expect(glyphMotion(140, N, d4e5, [])).toEqual({
      lunge: 'translate(4.5 -7.79)',
      aim: 'rotate(300)',
    });
    expect(glyphMotion(370, N, d4e5, [])).toEqual({
      lunge: 'translate(2.25 -3.9)',
      aim: 'rotate(285)',
    });
    expect(glyphMotion(T_END, N, d4e5, [])).toEqual({
      lunge: 'translate(0 0)',
      aim: 'rotate(270)',
    });
    expect(glyphMotion(140, S, { from: e5, to: e4 }, [])).toEqual({
      lunge: 'translate(4.5 7.79)',
      aim: 'rotate(60)',
    });
  });

  it('pushes a struck hoplite back after the hit, and only then', () => {
    const g6f6 = { from: g6, to: f6 };
    expect(glyphMotion(140, S, null, [g6f6]).lunge).toBe('translate(0 0)');
    expect(glyphMotion(270, S, null, [g6f6])).toEqual({
      lunge: 'translate(-3.5 0)',
      aim: 'rotate(90)',
    });
  });

  it('sparks where the strike lands, growing and fading until the strike is over', () => {
    const d4e5 = { from: d4, to: e5 };
    expect(sparkAt(139, d4e5)).toBeNull();
    const hit = sparkAt(140, d4e5);
    expect([hit?.inner, hit?.outer, hit?.opacity]).toEqual([3, 7, 1]);
    expect(hit?.lines[0]).toEqual({ x1: -4.1, y1: 12.9, x2: -0.24, y2: 13.94 });
    const later = sparkAt(290, d4e5);
    expect([later?.inner, later?.outer, later?.opacity]).toEqual([5.5, 11.5, 0.5]);
    expect(sparkAt(T_END, d4e5)).toBeNull();
  });
});
