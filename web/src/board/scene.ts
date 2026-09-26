// The board as a drawing (design-m2-m3 W2): what the authority says and what the player is doing, turned
// into every shape the board draws, where and how the prototype (spec/explorations/q28-move-input.html)
// and the rules demo (spec/explorations/v2-breadth-depth.html) draw it. Nothing here decides a rule: legal
// moves, strikes, damage, walls, supports and bonuses all come from the authority. Board.vue draws a scene
// as it is.

import type {
  Board,
  Facing,
  Hit,
  LegalAction,
  Piece,
  Preview,
  Side,
  Strike,
} from '../protocol/types';
import {
  type Arrow,
  type BadgeBox,
  type ChipBox,
  type Line,
  type Point,
  S,
  arrow,
  badgeBox,
  center,
  chevronPoints,
  chipBox,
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
  /** The Reveal phase: every strike, and what each struck hoplite takes. */
  | { readonly kind: 'reveal'; readonly strikes: readonly Strike[]; readonly hits: readonly Hit[] }
  /** The Damage phase, `t` ms in at Normal speed: the spear jab, and health dropping at the hit. */
  | {
      readonly kind: 'damage';
      readonly strikes: readonly Strike[];
      readonly hits: readonly Hit[];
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
  /** Whether the shield rim flashes, struck but taking no damage. */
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

/** A hoplite's bonus, in a chip beside it: breadth's front armor, or its attack from depth and the
 * centre. */
export interface SceneChip extends ChipBox {
  readonly kind: 'armor' | 'attack';
  readonly text: string;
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
  /** The name of each tile that no hoplite or ghost stands on, at its centre (spec 9.1). */
  readonly names: readonly { readonly name: string; readonly x: number; readonly y: number }[];
  readonly links: readonly (Line & { readonly foe: boolean })[];
  /** A dashed arrow from each supporter to the hoplite it supports. */
  readonly supports: readonly (Arrow & { readonly foe: boolean })[];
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
  readonly chips: readonly SceneChip[];
  readonly health: readonly SceneHealth[];
  readonly badges: readonly (BadgeBox & {
    readonly text: string;
    readonly zero: boolean;
    readonly range: boolean;
  })[];
  readonly sparks: readonly (Spark & { readonly blocked: boolean })[];
}

/** A strike to draw, and its class: plain, blocked (on a hoplite that takes nothing) or maybe (a target
 * still to choose). */
interface Drawn {
  readonly strike: Strike;
  readonly cls: '' | 'blocked' | 'maybe';
}

const REST = 'translate(0 0)';

/** Strikes sure to land, grey where the hoplite struck takes nothing. */
const landing = (strikes: readonly Strike[], unhurt: ReadonlySet<number>): Drawn[] =>
  strikes.map((strike) => ({ strike, cls: unhurt.has(strike.defender) ? 'blocked' : '' }));

/** The hoplites a preview's combat cannot hurt, whatever is chosen. */
const unhurtBy = (preview: Preview): ReadonlySet<number> =>
  new Set(preview.ranges.filter((r) => r.max === 0).map((r) => r.defender));

/** Half-points as the chips write them: ½, 1, 1½, 2 and so on. */
export const halves = (h: number): string =>
  `${h >= 2 ? Math.floor(h / 2) : ''}${h % 2 === 1 ? '½' : ''}`;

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
  /** The health number of `p`: at its back, where it stands or at `c` facing screen angle `aim`. */
  const health = (
    p: Piece,
    value = p.health,
    pop = false,
    c: Point = at(p.tile),
    aim = facingAngle(p.facing),
  ): SceneHealth => {
    const [x, y] = healthAt(c, aim);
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
  const badge = (on: ReadonlyMap<number, Piece>, id: number, text: string, zero: boolean) => ({
    ...badgeBox(place(on, id), text),
    text,
    zero,
    range: text.length > 1,
  });
  /** The damage badge over each struck piece of `on`: what its hit does. */
  const struck = (hits: readonly Hit[], on: ReadonlyMap<number, Piece>): Scene['badges'] =>
    hits.map((h) => badge(on, h.defender, `${h.damage}`, h.damage === 0));
  /** The ? over a striker that still needs a target. */
  const mark = (on: ReadonlyMap<number, Piece>, id: number): Point => {
    const [x, y] = place(on, id);
    return [n2(x - 16), n2(y - 13)];
  };
  /** The chips beside each piece of `on` with a bonus, but the one `moving`. */
  const chips = (on: Board, moving: number | null): SceneChip[] =>
    on.pieces
      .filter((p) => p.id !== moving)
      .flatMap((p) => {
        const c = at(p.tile);
        const out: SceneChip[] = [];
        if (p.breadth > 0) {
          const text = `${p.breadth}`;
          out.push({ ...chipBox(c, 'armor', text), kind: 'armor', text });
        }
        if (p.attack > 0) {
          const text = halves(p.attack);
          out.push({ ...chipBox(c, 'attack', text), kind: 'attack', text });
        }
        return out;
      });

  let glyphs = board.pieces.map((p) => glyph(p, hot(p)));
  let healths = board.pieces.map((p) => health(p));
  let shown: Board = board;
  let moving: number | null = null;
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
      const move = overlay.shown;
      const mover = move ? pieces.get(move.piece) : undefined;
      if (!move || !mover) break;
      // The mover's own glyph is faded at the origin of a step, and gone for a turn in place; its ghost
      // and health stand where the move ends.
      const step = move.to !== mover.tile;
      glyphs = board.pieces.flatMap((p) =>
        p !== mover ? [glyph(p, hot(p))] : step ? [glyph(p, `faded ${hot(p)}`.trim())] : [],
      );
      const moved = { ...mover, tile: move.to, facing: move.facing };
      ghost = glyph(moved, 'ghost hot');
      healths = [...board.pieces.filter((p) => p !== mover).map((p) => health(p)), health(moved)];
      if (step) {
        const [[x1, y1], [x2, y2]] = [at(mover.tile), at(move.to)];
        path = { x1: n2(x1), y1: n2(y1), x2: n2(x2), y2: n2(y2) };
      }
      const preview = overlay.preview;
      // Until its preview comes, the mover's bonuses are unknown where it goes.
      if (!preview) {
        moving = mover.id;
        break;
      }
      shown = preview;
      if (!overlay.showCombat) break;
      const after = new Map(preview.pieces.map((p) => [p.id, p]));
      const maybe = preview.options.flatMap((o) =>
        o.targets.map((strike): Drawn => ({ strike, cls: 'maybe' })),
      );
      strikes = arrows([...landing(preview.strikes, unhurtBy(preview)), ...maybe], after);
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
        p === mover ? health(p, p.health, false, [pose.x, pose.y], pose.angle) : health(p),
      );
      // The walls, supports and bonuses the mover brings form when it arrives.
      if (overlay.k < 1) {
        const walls = board.walls.filter((pair) => !pair.includes(mover.id));
        const supports = board.supports.filter((pair) => !pair.includes(mover.id));
        shown = { pieces: board.pieces, walls, supports };
        moving = mover.id;
      }
      break;
    }
    case 'assign': {
      const unhurt = unhurtBy(overlay.combat);
      const list: Drawn[] = [];
      for (const o of overlay.combat.options) {
        const pick = overlay.picks.get(o.striker);
        if (pick === undefined) marks.push(mark(pieces, o.striker));
        const chosen = o.targets.find((t) => t.defender === pick);
        if (chosen) list.push(...landing([chosen], unhurt));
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
    case 'reveal': {
      const unhurt = new Set(overlay.hits.filter((h) => h.damage === 0).map((h) => h.defender));
      strikes = arrows(landing(overlay.strikes, unhurt), pieces);
      badges = struck(overlay.hits, pieces);
      break;
    }
    case 'damage': {
      const { t, reduced, after, hits } = overlay;
      const taken = new Map(hits.map((h) => [h.defender, h.damage]));
      const hurt = (id: number): boolean => (taken.get(id) ?? 0) > 0;
      const unhurt = new Set(hits.filter((h) => h.damage === 0).map((h) => h.defender));
      strikes = arrows(landing(overlay.strikes, unhurt), pieces);
      badges = struck(hits, pieces);
      const swing = (s: Strike): Swing => ({
        from: place(pieces, s.attacker),
        to: place(pieces, s.defender),
      });
      const landed = reduced || t >= T_HIT;
      const left = new Map(after.pieces.map((p) => [p.id, p.health]));
      glyphs = board.pieces.map((p) => {
        const made = overlay.strikes.find((s) => s.attacker === p.id);
        const on = overlay.strikes.filter((s) => s.defender === p.id);
        // A hoplite that takes damage recoils from each strike on it; one that takes none clangs.
        const recoils = hurt(p.id) ? on.map(swing) : [];
        const motion = reduced
          ? null
          : glyphMotion(t, p.facing, made ? swing(made) : null, recoils);
        const clang = !reduced && landed && on.length > 0 && !hurt(p.id);
        return { ...glyph(p, hot(p)), ...motion, clang };
      });
      healths = board.pieces.map((p) => {
        const value = landed ? (left.get(p.id) ?? 0) : p.health;
        return health(p, value, value !== p.health);
      });
      if (!reduced) {
        sparks = overlay.strikes.flatMap((s) => {
          const spark = sparkAt(t, swing(s));
          return spark ? [{ ...spark, blocked: !hurt(s.defender) }] : [];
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

  const standing = new Map(shown.pieces.map((p) => [p.id, p]));
  const taken = new Set([...glyphs.map((g) => g.tile), ...(ghost ? [ghost.tile] : [])]);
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
    names: tiles(radius)
      .filter((t) => !taken.has(t.name))
      .map((t) => {
        const [x, y] = center(t.q, t.r);
        // The text's baseline sits 3 below the centre, so the name is centred on it.
        return { name: t.name, x: n2(x), y: n2(y + 3) };
      }),
    links: shown.walls.map(([left, right]) => ({
      ...link(place(standing, left), place(standing, right)),
      foe: standing.get(left)?.side === 'S',
    })),
    supports: shown.supports.map(([from, to]) => ({
      ...arrow(place(standing, from), place(standing, to), 0),
      foe: standing.get(to)?.side === 'S',
    })),
    glyphs,
    crosses,
    path,
    ghost,
    strikes,
    marks,
    rings,
    kites,
    chips: chips(shown, moving),
    health: healths,
    badges,
    sparks,
  };
}
