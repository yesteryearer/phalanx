// The strike (spec 9.6): every striker swings its spear onto its target and jabs, all at the same moment,
// because every strike lands together. Struck hoplites recoil, and a spark marks each hit. The timings and
// easing are the prototype's (spec/explorations/q28-move-input.html).

import { type Line, type Point, facingAngle, n2, polar, unit } from './geometry';

/** When the spear lands, in ms from the start of the Damage phase. */
export const T_HIT = 140;
/** When every glyph is back at rest. */
export const T_END = 540;
const T_HOLD = 200;
const T_RECOIL = 260;
const T_SPARK = 300;
const JAB = 9;
const RECOIL = 3.5;

const easeOut = (k: number): number => 1 - (1 - k) ** 3;
/** Ease-in-out cubic, the curve of every motion that starts and ends at rest. */
export const easeInOut = (k: number): number => (k < 0.5 ? 4 * k ** 3 : 1 - (-2 * k + 2) ** 3 / 2);

/** How far out a spear is at time t: out by the hit, held, then drawn back by the end. */
const jabK = (t: number): number =>
  t < T_HIT
    ? easeOut(t / T_HIT)
    : t < T_HOLD
      ? 1
      : Math.max(0, 1 - easeInOut(Math.min(1, (t - T_HOLD) / (T_END - T_HOLD))));

/** How far a struck hoplite is pushed back at time t. */
const recoilK = (t: number): number =>
  t > T_HIT && t < T_HIT + T_RECOIL ? Math.sin((Math.PI * (t - T_HIT)) / T_RECOIL) : 0;

/** The signed angle from `phi` to `a`, in degrees within [-180, 180). */
export const rel = (a: number, phi: number): number =>
  ((((a - phi + 180) % 360) + 360) % 360) - 180;

/** A strike, from the striker's tile centre to its target's. */
export interface Swing {
  readonly from: Point;
  readonly to: Point;
}

export interface GlyphMotion {
  /** The glyph's offset: its own jab plus every recoil. */
  readonly lunge: string;
  /** The spear's angle, turned onto the target while it jabs. */
  readonly aim: string;
}

export interface Spark {
  readonly lines: readonly Line[];
  readonly inner: number;
  readonly outer: number;
  readonly opacity: number;
}

/** A glyph's transforms at time t: facing `facing`, making `strike` if it strikes, and pushed back by each
 * damaging strike in `recoils`. */
export function glyphMotion(
  t: number,
  facing: number,
  strike: Swing | null,
  recoils: readonly Swing[],
): GlyphMotion {
  const phi = facingAngle(facing);
  let [x, y, angle] = [0, 0, phi];
  if (strike) {
    const [ux, uy] = unit(strike.from, strike.to);
    const k = jabK(t);
    x += ux * JAB * k;
    y += uy * JAB * k;
    angle += rel((Math.atan2(uy, ux) * 180) / Math.PI, phi) * k;
  }
  for (const r of recoils) {
    const [ux, uy] = unit(r.from, r.to);
    const k = recoilK(t);
    x += ux * RECOIL * k;
    y += uy * RECOIL * k;
  }
  return { lunge: `translate(${n2(x)} ${n2(y)})`, aim: `rotate(${n2(angle)})` };
}

/** The spark where `strike` lands at time t: six rays that grow and fade from the hit, or null outside it. */
export function sparkAt(t: number, strike: Swing): Spark | null {
  if (t < T_HIT || t >= Math.max(T_END, T_HIT + T_SPARK)) return null;
  const [ux, uy] = unit(strike.from, strike.to);
  const at: Point = [strike.to[0] - ux * 14, strike.to[1] - uy * 14];
  const k = Math.min(1, (t - T_HIT) / T_SPARK);
  const [inner, outer] = [3 + 5 * k, 7 + 9 * k];
  const lines = [15, 75, 135, 195, 255, 315].map((a) => {
    const [x1, y1] = polar(at, a, inner);
    const [x2, y2] = polar(at, a, outer);
    return { x1: n2(x1), y1: n2(y1), x2: n2(x2), y2: n2(y2) };
  });
  return { lines, inner: n2(inner), outer: n2(outer), opacity: n2(1 - k) };
}
