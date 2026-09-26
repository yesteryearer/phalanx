// The board as a drawing (design-m2-m3 W2): what the authority says and what the player is doing, turned
// into every shape the board draws, where and how the prototype (spec/explorations/q28-move-input.html)
// draws it. Nothing here decides a rule: legal moves, strikes, damage and walls all come from the
// authority. Board.vue draws a scene as it is.

import type { Board, Facing, LegalAction, Piece, Preview, Side, Strike } from '../protocol/types';
import {
  type Arrow,
  type BadgeBox,
  type Line,
  type Point,
  S,
  arrow,
  badgeBox,
  center,
  chevronPoints,
  facingAngle,
  healthAt,
  hexPoints,
  kitePoints,
  link,
  n2,
  tileAt,
  tiles,
  viewBox,
} from './geometry';
import { glidePose } from './glide';
import { type Spark, type Swing, T_HIT, glyphMotion, sparkAt } from './jab';

/** What is drawn over the pieces. */
export type Overlay =
  | { readonly kind: 'none' }
  /** A move window (spec 9.4): the selected hoplite's corner targets, and the move under the pointer or
   * waiting for End turn, with its preview. `actions` are the side's legal actions. */
  | {
      readonly kind: 'move';
      readonly selected: number | null;
      readonly actions: readonly LegalAction[];
      readonly shown: LegalAction | null;
      /** The notation of the corner target to light. */
      readonly lit: string | null;
      /** The preview of `shown`, once the authority has sent it. */
      readonly preview: Preview | null;
      /** Whether the preview's combat is drawn (the Combat preview setting). */
      readonly showCombat: boolean;
    }
  /** The Move phase: the hoplite `piece` glides from `from` to where it stands, `k` of the way. */
  | {
      readonly kind: 'glide';
      readonly piece: number;
      readonly from: { readonly tile: string; readonly facing: Facing };
      readonly k: number;
    }
  /** Assigning attacks (spec 9.5): `picks` maps strikers to their targets. */
  | {
      readonly kind: 'assign';
      readonly combat: Preview;
      readonly picks: ReadonlyMap<number, number>;
      readonly selected: number | null;
    }
  /** The Reveal phase: every strike and the damage it does. */
  | { readonly kind: 'reveal'; readonly strikes: readonly Strike[] }
  /** The Damage phase, `t` ms in at Normal speed: the spear jab, and health dropping at the hit. */
  | {
      readonly kind: 'damage';
      readonly strikes: readonly Strike[];
      readonly t: number;
      readonly after: Board;
      readonly reduced: boolean;
    }
  /** The Fallen phase: the fallen fade and are crossed out before they are removed. */
  | { readonly kind: 'fallen'; readonly removed: readonly number[]; readonly after: Board };

export interface SceneInput {
  /** The pieces as they stand, before any move shown or damage done. */
  readonly board: Board;
  readonly radius: number;
  readonly last: { readonly from: string; readonly to: string } | null;
  /** Whose glyphs take taps: the side to move, or every glyph while assigning. */
  readonly hot: Side | 'all' | null;
  readonly overlay: Overlay;
}

export interface SceneGlyph {
  readonly id: number;
  readonly side: Side;
  readonly tile: string;
  readonly x: number;
  readonly y: number;
  readonly lunge: string;
  readonly aim: string;
  /** Classes beside `glyph` and its side's: hot, faded, ghost, dying. */
  readonly cls: string;
  /** Whether the shield rim flashes from a strike stopped at 0. */
  readonly clang: boolean;
}

export interface SceneKite {
  readonly points: string;
  readonly chevron: string;
  readonly on: boolean;
  readonly action: string;
  readonly tile: string;
  readonly facing: number;
}

export interface SceneHealth {
  readonly id: number;
  readonly x: number;
  readonly y: number;
  readonly value: number;
  /** Whether the number pops, having just dropped. */
  readonly pop: boolean;
}

/** Every shape of the board, layer by layer in the prototype's order. */
export interface Scene {
  readonly viewBox: string;
  /** Whether strikes and badges fade in, as they do when revealed. */
  readonly animateIn: boolean;
  /** The side making the move or the picks, whose colours the selection and targets take; none while
   * nobody is choosing. */
  readonly acting: Side | null;
  readonly tiles: readonly {
    readonly name: string;
    readonly points: string;
    readonly cls: string;
  }[];
  readonly centreRing: string;
  /** Outlines of the last move's tiles. */
  readonly last: readonly string[];
  readonly links: readonly (Line & { readonly foe: boolean })[];
  readonly glyphs: readonly SceneGlyph[];
  readonly crosses: readonly Line[];
  /** A pending move's dotted path, drawn under its ghost. */
  readonly path: Line | null;
  /** Where a pending move leaves its hoplite. */
  readonly ghost: SceneGlyph | null;
  readonly strikes: readonly (Arrow & { readonly cls: string })[];
  readonly marks: readonly Point[];
  readonly rings: readonly Point[];
  readonly kites: readonly SceneKite[];
  readonly health: readonly SceneHealth[];
  readonly badges: readonly (BadgeBox & { readonly text: string; readonly zero: boolean })[];
  readonly sparks: readonly (Spark & { readonly blocked: boolean })[];
}

/** A strike to draw, and its class: plain, blocked (stopped at 0) or maybe (a target still to choose). */
interface Drawn {
  readonly strike: Strike;
  readonly cls: '' | 'blocked' | 'maybe';
}

const REST = 'translate(0 0)';
const certain = (strike: Strike): Drawn => ({ strike, cls: strike.damage === 0 ? 'blocked' : '' });

/** The board drawn for `input`. */
export function scene(input: SceneInput): Scene {
  const { board, radius, overlay } = input;
  const at = (tile: string): Point => {
    const t = tileAt(tile, radius);
    if (!t) throw new Error(`the authority named no tile ${tile}`);
    return center(t.q, t.r);
  };
  const pieces = new Map(board.pieces.map((p) => [p.id, p]));
  const hot = (p: Piece): string => (input.hot === 'all' || input.hot === p.side ? 'hot' : '');
  const glyph = (p: Piece, cls: string): SceneGlyph => {
    const [x, y] = at(p.tile);
    const aim = `rotate(${facingAngle(p.facing)})`;
    return {
      id: p.id,
      side: p.side,
      tile: p.tile,
      x: n2(x),
      y: n2(y),
      lunge: REST,
      aim,
      cls,
      clang: false,
    };
  };
  const health = (p: Piece, value = p.health, pop = false, c: Point = at(p.tile)): SceneHealth => {
    const [x, y] = healthAt(c);
    return { id: p.id, x, y, value: Math.max(0, value), pop };
  };
  /** Where the piece `id` of the board `on` stands. */
  const place = (on: ReadonlyMap<number, Piece>, id: number): Point => {
    const p = on.get(id);
    if (!p) throw new Error(`the authority named no piece ${id} on this board`);
    return at(p.tile);
  };
  /** Arrows between the pieces of `on`, each pair that strikes both ways drawn side by side. */
  const arrows = (list: readonly Drawn[], on: ReadonlyMap<number, Piece>): Scene['strikes'] =>
    list.map(({ strike: s, cls }) => {
      const both = list.some(
        (o) => o.strike.attacker === s.defender && o.strike.defender === s.attacker,
      );
      return { ...arrow(place(on, s.attacker), place(on, s.defender), both ? 4.5 : 0), cls };
    });
  /** The damage badge over each struck piece of `on`, summing its strikes, in the order they name it. */
  const sums = (strikes: readonly Strike[], on: ReadonlyMap<number, Piece>): Scene['badges'] => {
    const total = new Map<number, number>();
    for (const s of strikes) total.set(s.defender, (total.get(s.defender) ?? 0) + s.damage);
    return [...total].map(([id, damage]) => badge(on, id, `${damage}`, damage === 0));
  };
  const badge = (on: ReadonlyMap<number, Piece>, id: number, text: string, zero: boolean) => ({
    ...badgeBox(place(on, id), text),
    text,
    zero,
  });
  /** The ? over a striker that still needs a target. */
  const mark = (on: ReadonlyMap<number, Piece>, id: number): Point => {
    const [x, y] = place(on, id);
    return [n2(x - 16), n2(y - 13)];
  };

  let glyphs = board.pieces.map((p) => glyph(p, hot(p)));
  let healths = board.pieces.map((p) => health(p));
  let walled: Board = board;
  let legal = new Set<string>();
  let selected: string | null = null;
  let path: Line | null = null;
  let ghost: SceneGlyph | null = null;
  let crosses: Line[] = [];
  let strikes: Scene['strikes'] = [];
  let marks: Point[] = [];
  const rings: Point[] = [];
  let kites: SceneKite[] = [];
  let badges: Scene['badges'] = [];
  let sparks: Scene['sparks'] = [];

  switch (overlay.kind) {
    case 'none':
      break;
    case 'move': {
      const chosen = overlay.selected === null ? undefined : pieces.get(overlay.selected);
      const own = chosen ? overlay.actions.filter((a) => a.piece === chosen.id) : [];
      selected = chosen?.tile ?? null;
      legal = new Set(own.filter((a) => a.to !== chosen?.tile).map((a) => a.to));
      kites = own.map((a) => {
        const c = at(a.to);
        const [points, chevron] = [kitePoints(c, a.facing), chevronPoints(c, a.facing)];
        return {
          points,
          chevron,
          on: a.n === overlay.lit,
          action: a.n,
          tile: a.to,
          facing: a.facing,
        };
      });
      const shown = overlay.shown;
      const mover = shown ? pieces.get(shown.piece) : undefined;
      if (!shown || !mover) break;
      // The mover's own glyph is faded at the origin of a step, and gone for a turn in place; its ghost
      // and health stand where the move ends.
      const step = shown.to !== mover.tile;
      glyphs = board.pieces.flatMap((p) =>
        p !== mover ? [glyph(p, hot(p))] : step ? [glyph(p, `faded ${hot(p)}`.trim())] : [],
      );
      const moved = { ...mover, tile: shown.to, facing: shown.facing };
      ghost = glyph(moved, 'ghost hot');
      healths = [...board.pieces.filter((p) => p !== mover).map((p) => health(p)), health(moved)];
      if (step) {
        const [[x1, y1], [x2, y2]] = [at(mover.tile), at(shown.to)];
        path = { x1: n2(x1), y1: n2(y1), x2: n2(x2), y2: n2(y2) };
      }
      const preview = overlay.preview;
      if (!preview) break;
      walled = preview;
      if (!overlay.showCombat) break;
      const after = new Map(preview.pieces.map((p) => [p.id, p]));
      const maybe = preview.options.flatMap((o) =>
        o.targets.map((strike): Drawn => ({ strike, cls: 'maybe' })),
      );
      strikes = arrows([...preview.strikes.map(certain), ...maybe], after);
      marks = preview.options.map((o) => mark(after, o.striker));
      badges = preview.ranges.map((r) =>
        badge(after, r.defender, r.min === r.max ? `${r.min}` : `${r.min}–${r.max}`, r.max === 0),
      );
      break;
    }
    case 'glide': {
      const mover = pieces.get(overlay.piece);
      if (!mover) break;
      const from = { at: at(overlay.from.tile), facing: overlay.from.facing };
      const pose = glidePose(overlay.k, from, { at: at(mover.tile), facing: mover.facing });
      glyphs = board.pieces.map((p) =>
        p === mover
          ? { ...glyph(p, hot(p)), x: pose.x, y: pose.y, aim: `rotate(${pose.angle})` }
          : glyph(p, hot(p)),
      );
      healths = board.pieces.map((p) =>
        p === mover ? health(p, p.health, false, [pose.x, pose.y]) : health(p),
      );
      // A wall the mover joins forms when it arrives.
      if (overlay.k < 1) {
        const walls = board.walls.filter((pair) => !pair.includes(mover.id));
        walled = { pieces: board.pieces, walls };
      }
      break;
    }
    case 'assign': {
      const list: Drawn[] = [];
      for (const o of overlay.combat.options) {
        const pick = overlay.picks.get(o.striker);
        if (pick === undefined) marks.push(mark(pieces, o.striker));
        const chosen = o.targets.find((t) => t.defender === pick);
        if (chosen) list.push(certain(chosen));
        else if (o.striker === overlay.selected) {
          selected = pieces.get(o.striker)?.tile ?? null;
          for (const t of o.targets) {
            list.push({ strike: t, cls: 'maybe' });
            const [x, y] = place(pieces, t.defender);
            rings.push([n2(x), n2(y)]);
          }
        }
      }
      strikes = arrows(list, pieces);
      break;
    }
    case 'reveal':
      strikes = arrows(overlay.strikes.map(certain), pieces);
      badges = sums(overlay.strikes, pieces);
      break;
    case 'damage': {
      const { t, reduced, after } = overlay;
      strikes = arrows(overlay.strikes.map(certain), pieces);
      badges = sums(overlay.strikes, pieces);
      const swing = (s: Strike): Swing => ({
        from: place(pieces, s.attacker),
        to: place(pieces, s.defender),
      });
      const landed = reduced || t >= T_HIT;
      const left = new Map(after.pieces.map((p) => [p.id, p.health]));
      glyphs = board.pieces.map((p) => {
        const made = overlay.strikes.find((s) => s.attacker === p.id);
        const recoils = overlay.strikes
          .filter((s) => s.defender === p.id && s.damage > 0)
          .map(swing);
        const motion = reduced
          ? null
          : glyphMotion(t, p.facing, made ? swing(made) : null, recoils);
        const clang =
          !reduced && landed && overlay.strikes.some((s) => s.defender === p.id && s.damage === 0);
        return { ...glyph(p, hot(p)), ...motion, clang };
      });
      healths = board.pieces.map((p) => {
        const value = landed ? (left.get(p.id) ?? 0) : p.health;
        return health(p, value, value !== p.health);
      });
      if (!reduced) {
        sparks = overlay.strikes.flatMap((s) => {
          const spark = sparkAt(t, swing(s));
          return spark ? [{ ...spark, blocked: s.damage === 0 }] : [];
        });
      }
      break;
    }
    case 'fallen': {
      const left = new Map(overlay.after.pieces.map((p) => [p.id, p.health]));
      const fallen = board.pieces.filter((p) => overlay.removed.includes(p.id));
      glyphs = board.pieces.map((p) => glyph(p, fallen.includes(p) ? 'dying' : hot(p)));
      healths = board.pieces.map((p) => health(p, left.get(p.id) ?? 0));
      crosses = fallen.flatMap((p) => {
        const [x, y] = at(p.tile);
        return [
          { x1: n2(x - 9), y1: n2(y - 9), x2: n2(x + 9), y2: n2(y + 9) },
          { x1: n2(x + 9), y1: n2(y - 9), x2: n2(x - 9), y2: n2(y + 9) },
        ];
      });
      break;
    }
  }

  const linked = new Map(walled.pieces.map((p) => [p.id, p]));
  // A move window belongs to the side to move, and picks to the selected striker's side.
  const acting =
    overlay.kind === 'move' && input.hot !== 'all'
      ? input.hot
      : overlay.kind === 'assign' && overlay.selected !== null
        ? (pieces.get(overlay.selected)?.side ?? null)
        : null;
  return {
    viewBox: viewBox(radius),
    animateIn: overlay.kind === 'reveal',
    acting,
    tiles: tiles(radius).map((t) => {
      let cls = 'tile';
      if (t.q === 0 && t.r === 0) cls += ' centre';
      if (legal.has(t.name)) cls += ' legal hot';
      if (t.name === selected) cls += ' sel';
      return { name: t.name, points: hexPoints(center(t.q, t.r)), cls };
    }),
    centreRing: hexPoints(center(0, 0), S - 6),
    last: input.last
      ? [...new Set([input.last.from, input.last.to])].map((t) => hexPoints(at(t)))
      : [],
    links: walled.walls.map(([left, right]) => ({
      ...link(place(linked, left), place(linked, right)),
      foe: linked.get(left)?.side === 'S',
    })),
    glyphs,
    crosses,
    path,
    ghost,
    strikes,
    marks,
    rings,
    kites,
    health: healths,
    badges,
    sparks,
  };
}
