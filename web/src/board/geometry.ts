// Board geometry, exactly the prototype's (spec/explorations/q28-move-input.html): pointy-top hexagons
// of size S in axial coordinates (spec 3.1), with screen angles growing clockwise because y points down.

/** Centre-to-corner size of a tile. */
export const S = 34;
const R3 = Math.sqrt(3);
const D2R = Math.PI / 180;

export type Point = readonly [x: number, y: number];

export interface Tile {
  readonly q: number;
  readonly r: number;
  readonly name: string;
}

export interface Line {
  readonly x1: number;
  readonly y1: number;
  readonly x2: number;
  readonly y2: number;
}

export interface Arrow extends Line {
  readonly head: string;
}

export interface BadgeBox {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly textX: number;
  readonly textY: number;
}

/** A bonus chip: its box, where its text starts, and its icon, a dot at `icon` for armor or the
 * `triangle` for attack. */
export interface ChipBox extends BadgeBox {
  readonly icon: Point;
  readonly triangle: string;
}

/** Rounds to two decimals, as every coordinate is written. */
export const n2 = (v: number): number => Math.round(v * 100) / 100;

/** The pixel centre of the tile at axial (q, r). */
export const center = (q: number, r: number): Point => [S * R3 * (q + r / 2), S * 1.5 * r];

/** The screen angle of facing `f` (spec 3.2): 0 points up, then clockwise. */
export const facingAngle = (f: number): number => (270 + 60 * f) % 360;

/** The point `d` away from `p` at screen angle `deg`. */
export const polar = ([x, y]: Point, deg: number, d: number): Point => [
  x + d * Math.cos(deg * D2R),
  y + d * Math.sin(deg * D2R),
];

/** An SVG points list, rounded. */
export const points = (list: readonly Point[]): string =>
  list.map(([x, y]) => `${n2(x)},${n2(y)}`).join(' ');

/** The corners of the hexagon of the given size around `c`. */
export const hexPoints = (c: Point, size = S): string =>
  points([0, 1, 2, 3, 4, 5].map((i) => polar(c, 60 * i - 30, size)));

/** The name of the tile at (q, r) on a board of radius `radius` (spec 5.1): file, then rank. */
export const tileName = (q: number, r: number, radius = 4): string =>
  `${String.fromCharCode(97 + q + radius)}${radius + 1 - r}`;

const onBoard = (q: number, r: number, radius: number): boolean =>
  Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r)) <= radius;

/** Every tile of a board of radius `radius`, in canonical order: rank ascending, then file (spec 5.1). */
export function tiles(radius = 4): Tile[] {
  const out: Tile[] = [];
  for (let r = radius; r >= -radius; r--) {
    for (let q = -radius; q <= radius; q++) {
      if (onBoard(q, r, radius)) out.push({ q, r, name: tileName(q, r, radius) });
    }
  }
  return out;
}

/** The coordinates of the tile a name gives, or null when there is no such tile. */
export function tileAt(name: string, radius = 4): { q: number; r: number } | null {
  const m = /^([a-z])([1-9]\d?)$/.exec(name);
  if (!m?.[1] || !m[2]) return null;
  const q = m[1].charCodeAt(0) - 97 - radius;
  const r = radius + 1 - Number(m[2]);
  return onBoard(q, r, radius) ? { q, r } : null;
}

/** The SVG viewBox that frames every tile of the board, with a margin of 10. */
export function viewBox(radius = 4): string {
  const cs = tiles(radius).map((t) => center(t.q, t.r));
  const xs = cs.map(([x]) => x);
  const ys = cs.map(([, y]) => y);
  const x0 = Math.min(...xs) - (S * R3) / 2;
  const x1 = Math.max(...xs) + (S * R3) / 2;
  const y0 = Math.min(...ys) - S;
  const y1 = Math.max(...ys) + S;
  const pad = 10;
  return [x0 - pad, y0 - pad, x1 - x0 + 2 * pad, y1 - y0 + 2 * pad].map(n2).join(' ');
}

/** A hoplite's spear, pointing right: the glyph turns it to the facing. */
export const WEDGE = ((): string => {
  const b = 40 * D2R;
  const [bx, by] = [n2(10.5 * Math.cos(b)), n2(10.5 * Math.sin(b))];
  return `M 23 0 L ${bx} ${by} L ${bx} ${-by} Z`;
})();

/** Where a hoplite's health is written: at its back, 17 out opposite its spear at screen angle `aim`, in
 * the open space behind it (the owner's call, spec 9.1). The text's baseline sits 3.6 below the point, so
 * the number is centred on it. */
export function healthAt(c: Point, aim: number): Point {
  const [x, y] = polar(c, aim + 180, 17);
  return [n2(x), n2(y + 3.6)];
}

/** The sixth of a tile that points at facing `f`'s corner: centre, edge middle, corner, next edge middle. */
export function kitePoints(c: Point, f: number): string {
  const phi = facingAngle(f);
  const m = (S * R3) / 2;
  return points([c, polar(c, phi - 30, m), polar(c, phi, S), polar(c, phi + 30, m)]);
}

/** The chevron drawn in a kite, pointing at its corner. */
export function chevronPoints(c: Point, f: number): string {
  const phi = facingAngle(f);
  return points([
    polar(c, phi, S * 0.86),
    polar(c, phi - 9, S * 0.63),
    polar(c, phi + 9, S * 0.63),
  ]);
}

/** A damage badge's box and text anchor, centred above-right of the hoplite on `c`, resting on its shield
 * (spec 9.1). A range's text is smaller, so its box stays clear of the spear. */
export function badgeBox(c: Point, text: string): BadgeBox {
  const [x, y] = [c[0] + 18.5, c[1] - 16];
  const range = text.length > 1;
  const width = range ? Math.max(16.6, 2.9 + 5.1 * text.length) : 16.6;
  return {
    x: n2(x - width / 2),
    y: n2(y - 7.5),
    width: n2(width),
    height: 15,
    textX: n2(x),
    textY: n2(y + (range ? 3 : 3.8)),
  };
}

/** A bonus chip beside the hoplite on `c` (spec 9.1), the same place whatever it faces: breadth's armor
 * below right, hanging from its inner top corner at (7, 14.5) and growing right; the attack from depth
 * and the centre below left, from (−7, 14.5), growing left. */
export function chipBox(c: Point, kind: 'armor' | 'attack', text: string): ChipBox {
  const width = 13 + 5.2 * text.length;
  const top = c[1] + 14.5;
  const x = kind === 'armor' ? c[0] + 7 : c[0] - 7 - width;
  const [ix, iy] = [x + 5.5, top + 5.5];
  return {
    x: n2(x),
    y: n2(top),
    width: n2(width),
    height: 11,
    textX: n2(x + 10),
    textY: n2(iy + 3.1),
    icon: [n2(ix), n2(iy)],
    triangle:
      kind === 'attack'
        ? points([
            [ix, iy - 3.2],
            [ix + 2.8, iy + 3.1],
            [ix - 2.8, iy + 3.1],
          ])
        : '',
  };
}

/** The unit vector from p1 to p2. */
export function unit(p1: Point, p2: Point): Point {
  const [dx, dy] = [p2[0] - p1[0], p2[1] - p1[1]];
  const len = Math.hypot(dx, dy);
  return [dx / len, dy / len];
}

/** The strike arrow from the hoplite on p1 to the one on p2, shifted sideways by `offset` when the two
 * strike each other. */
export function arrow(p1: Point, p2: Point, offset: number): Arrow {
  const [ux, uy] = unit(p1, p2);
  const [px, py] = [-uy, ux];
  const [gap, h, w] = [15.5, 7, 3.8];
  const [sx, sy] = [p1[0] + px * offset + ux * gap, p1[1] + py * offset + uy * gap];
  const [ex, ey] = [p2[0] + px * offset - ux * gap, p2[1] + py * offset - uy * gap];
  const [bx, by] = [ex - ux * h, ey - uy * h];
  return {
    x1: n2(sx),
    y1: n2(sy),
    x2: n2(bx + ux),
    y2: n2(by + uy),
    head: points([
      [ex, ey],
      [bx + px * w, by + py * w],
      [bx - px * w, by - py * w],
    ]),
  };
}

/** The wall link between two side-by-side friends, stopping short of their shields. */
export function link(p1: Point, p2: Point): Line {
  const [ux, uy] = unit(p1, p2);
  return {
    x1: n2(p1[0] + ux * 11),
    y1: n2(p1[1] + uy * 11),
    x2: n2(p2[0] - ux * 11),
    y2: n2(p2[1] - uy * 11),
  };
}
