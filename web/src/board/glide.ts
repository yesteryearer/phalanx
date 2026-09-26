// The Move phase (spec 9.6): the moved hoplite glides from its origin to its destination, easing in and
// out, and turns the shorter way round (design-m2-m3 U12).

import { type Point, facingAngle, n2 } from './geometry';
import { easeInOut, rel } from './jab';

export interface Pose {
  readonly x: number;
  readonly y: number;
  readonly angle: number;
}

/** Where a hoplite gliding from `from` to `to` stands, and which way it points, `k` of the way through. */
export function glidePose(
  k: number,
  from: { readonly at: Point; readonly facing: number },
  to: { readonly at: Point; readonly facing: number },
): Pose {
  const e = easeInOut(k);
  const a0 = facingAngle(from.facing);
  const angle = a0 + rel(facingAngle(to.facing), a0) * e;
  return {
    x: n2(from.at[0] + (to.at[0] - from.at[0]) * e),
    y: n2(from.at[1] + (to.at[1] - from.at[1]) * e),
    angle: n2(((angle % 360) + 360) % 360),
  };
}
