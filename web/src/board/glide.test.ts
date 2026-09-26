import { describe, expect, it } from 'vitest';

import { center } from './geometry';
import { glidePose } from './glide';

const [g5, g6] = [center(2, 0), center(2, -1)];
const N = 0;
const NE = 1;
const NW = 5;

describe('the move glide (spec 9.6, design U12)', () => {
  it('eases from the origin to the destination, turning the shorter way', () => {
    expect(glidePose(0, { at: g5, facing: N }, { at: g6, facing: NW })).toEqual({
      x: 117.78,
      y: 0,
      angle: 270,
    });
    // Ease-in-out cubic: a quarter of the time covers a sixteenth of the way.
    expect(glidePose(0.25, { at: g5, facing: N }, { at: g6, facing: NW })).toEqual({
      x: 115.94,
      y: -3.19,
      angle: 266.25,
    });
    expect(glidePose(0.5, { at: g5, facing: N }, { at: g6, facing: NW })).toEqual({
      x: 103.06,
      y: -25.5,
      angle: 240,
    });
    expect(glidePose(1, { at: g5, facing: N }, { at: g6, facing: NW })).toEqual({
      x: 88.33,
      y: -51,
      angle: 210,
    });
  });

  it('turns in place across north the short way round', () => {
    // NW is 210 on screen and NE is 330: clockwise through north, 120 degrees.
    expect(glidePose(0.5, { at: g5, facing: NW }, { at: g5, facing: NE }).angle).toBe(270);
    expect(glidePose(0.5, { at: g5, facing: NE }, { at: g5, facing: NW }).angle).toBe(270);
  });
});
