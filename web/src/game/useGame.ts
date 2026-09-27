// The game controller: it talks to the authority, feeds its events to the presentation queue, turns taps
// and keys into orders and assignments, lets the player look back through the move tree and branch from
// it, and gives the screen everything it shows as reactive state. Against Diogenes it takes input only
// for the human's side, says what Diogenes is doing while it decides, and keeps a live game view-only. The authority's messages are held whole
// in shallow refs and replaced, never made deeply reactive.

import { computed, markRaw, shallowRef } from 'vue';

import { AuthorityRefusal, type Client } from '../authority/client';
import { type Scene, type SceneInput, scene as draw } from '../board/scene';
import type { Tap } from '../board/tap';
import type {
  AuthorityEvent,
  Board,
  Call,
  LegalAction,
  Pair,
  Position,
  Preview,
  Reason,
  Replies,
  Result,
  Side,
  View,
} from '../protocol/types';
import type { Settings } from '../settings/settings';
import {
  type AssignInput,
  type Assigning,
  complete,
  nextAssigning,
  picksOnBoard,
  startAssigning,
  whoAssigns,
} from './assign';
import {
  computerStatus,
  describeResult,
  lookingAt,
  moveStatus,
  phaseStatus,
  roundOf,
  sideName,
} from './format';
import { type Input, NO_ORDERS, type Orders, nextOrders } from './orders';
import { phaseClasses } from './phases';
import { type Clock, type Shown, presenter } from './presentation';
import { type Row, rows, stepFrom } from './tree';

export interface GameDeps {
  /** Connects to the authority, which gives each event to `onEvent` and says if it fails. */
  readonly connect: (
    onEvent: (event: AuthorityEvent) => void,
    onFailure: () => void,
  ) => Pick<Client, 'call'>;
  readonly clock: Clock;
  readonly settings: () => Settings;
  /** Whether the system asks for reduced motion. */
  readonly reduced: () => boolean;
  /** Today's date for the record, as YYYY-MM-DD. */
  readonly today: () => string;
  /** A fresh seed for Diogenes: a whole number from 0 to 2^53 − 1. */
  readonly seed: () => number;
}

/** The side chosen on the New game screen: one of the two, or either at random for each game. */
export type SideChoice = Side | 'random';

/** A game against Diogenes: the side the human plays, and Diogenes' simulations a move. */
export interface Opponent {
  readonly human: Side;
  readonly simulations: number;
}

export interface Control {
  readonly shown: boolean;
  readonly enabled: boolean;
}

export interface Controls {
  readonly endTurn: Control;
  readonly cancel: Control;
  readonly lock: Control;
  readonly undo: Control;
  readonly back: Control;
}

export interface Over {
  readonly result: Result;
  readonly reason: Reason;
  /** The result in words. */
  readonly words: string;
}

/** A move window: the legal actions from a position, the orders given there, and the previews asked for. */
interface MoveWindow {
  /** The position of the move tree it is at, or null for the game itself. */
  readonly node: number | null;
  readonly actions: readonly LegalAction[];
  readonly orders: Orders;
  readonly previews: ReadonlyMap<string, Preview>;
}

/** A variation's targets being chosen: both sides in turn, openly (spec 9.3). */
interface Variation {
  readonly action: string;
  readonly combat: Preview;
  /** The sides still to choose after the one choosing now. */
  readonly after: readonly Side[];
  /** The picks locked in so far: Athens', then Sparta's. */
  readonly picks: readonly [readonly Pair[], readonly Pair[]];
  readonly assigning: Assigning;
}

/** A position of the move tree on the board while looking back. */
interface Browse {
  readonly node: number;
  readonly position: Position;
  readonly window: MoveWindow;
  readonly variation: Variation | null;
}

const NOTHING_SHOWN: Shown = {
  view: null,
  frame: null,
  phase: 'move',
  skipped: new Set(),
  last: null,
};
const openWindow = (node: number | null, actions: readonly LegalAction[] = []): MoveWindow => ({
  node,
  actions,
  orders: NO_ORDERS,
  previews: new Map(),
});
const other = (side: Side): Side => (side === 'A' ? 'S' : 'A');
const index = (side: Side): 0 | 1 => (side === 'A' ? 0 : 1);

/** Whether the game has a turn whose targets are still being chosen: in the record, not yet in the tree.
 * The game's position is then that turn, and the tree's last position is the one before it. */
const pendingTurn = (view: View): boolean => view.moves.length >= view.tree.main.length;

/** Whether two views ask for the same decision: they differ at most in the move tree, which a variation
 * grows while the game waits. */
const sameDecision = (a: View, b: View): boolean =>
  JSON.stringify({ ...a, tree: null }) === JSON.stringify({ ...b, tree: null });

/** Whether the human decides for `side`: always in a local game, for their own side against Diogenes. */
const yours = (view: View, side: Side): boolean => view.you === 'both' || view.you === side;

/** Whether a game against Diogenes is under way: looking back is then view-only (spec 9.3). */
const underWay = (view: View | null): boolean =>
  view !== null && view.you !== 'both' && view.stage.kind !== 'over';

/** Whether `side` has still to lock in a variation's picks. */
const chooses = (v: Variation, side: Side): boolean =>
  v.assigning.side === side || v.after.includes(side);

export function useGame(deps: GameDeps) {
  const shown = shallowRef<Shown>(NOTHING_SHOWN);
  const live = shallowRef<MoveWindow>(openWindow(null));
  const assigning = shallowRef<Assigning | null>(null);
  const browse = shallowRef<Browse | null>(null);
  const over = shallowRef<Over | null>(null);
  const failed = shallowRef(false);
  const notice = shallowRef<string | null>(null);
  const opponent = shallowRef<Opponent | null>(null);
  /** The view whose decision window is open in the game: replies meant for an older one are dropped. */
  let window: View | null = null;
  /** Counts the positions looked at: replies meant for an earlier one are dropped. */
  let looking = 0;

  const present = presenter(
    deps.clock,
    () => ({ speed: deps.settings().speed, reduced: deps.reduced() }),
    {
      change: (s) => {
        shown.value = markRaw(s);
        opened(s);
      },
      done: () => void ask({ type: 'presentationDone' }),
      over: (result, reason) => {
        const v = shown.value.view;
        const words = describeResult(result, reason, v?.pointsToWin ?? 5, v?.roundLimit ?? 60);
        over.value = { result, reason, words };
      },
    },
  );
  const client = deps.connect(
    (event) => {
      present.push([event]);
    },
    () => (failed.value = true),
  );

  /** Sends a call; a refusal is shown as a notice, and gives null. */
  async function ask<C extends Call>(call: C): Promise<Replies[C['type']] | null> {
    try {
      return await client.call(call);
    } catch (e) {
      if (!(e instanceof AuthorityRefusal)) throw e;
      notice.value = `Not accepted: ${e.message}`;
      return null;
    }
  }

  /** Opens a decision window when the queue reaches one: a move to choose, or picks to make. A view that
   * asks for the decision already open keeps its window, and what has been chosen in it. */
  function opened({ view, frame }: Shown): void {
    if (!view || frame || view === window || (window && sameDecision(window, view))) return;
    if (view.stage.kind === 'move') {
      window = view;
      live.value = openWindow(null);
      // Diogenes' own move window stays shut: the authority wakes it.
      if (!yours(view, view.stage.side)) return;
      void ask({ type: 'legalActions' }).then((list) => {
        if (list && window === view) live.value = { ...live.value, actions: markRaw(list) };
      });
    } else if (view.stage.kind === 'assign') {
      window = view;
      const side = whoAssigns(view);
      assigning.value = side ? startAssigning(view.stage.combat, side) : null;
    }
  }

  const idle = (): View | null => (shown.value.frame ? null : shown.value.view);

  /** The move window that takes input now, if one does. */
  function activeWindow(): MoveWindow | null {
    const b = browse.value;
    if (b) return b.variation || b.position.over || underWay(shown.value.view) ? null : b.window;
    const view = idle();
    return view?.stage.kind === 'move' && yours(view, view.stage.side) ? live.value : null;
  }

  function setWindow(next: MoveWindow): void {
    const b = browse.value;
    if (next.node === b?.node) browse.value = { ...b, window: next };
    else if (!b && next.node === null) live.value = next;
  }

  /** The preview of `n` in the window at `node`, asked for once and kept while that window is open. */
  async function preview(node: number | null, n: string): Promise<Preview | null> {
    const [view, look] = [window, looking];
    const call =
      node === null
        ? ({ type: 'preview', action: n } as const)
        : ({ type: 'preview', action: n, node } as const);
    const found = await ask(call);
    const open = node === null ? window === view && !browse.value : looking === look;
    const w = node === null ? live.value : browse.value?.window;
    if (!found || !open || !w) return null;
    setWindow({ ...w, previews: new Map(w.previews).set(n, markRaw(found)) });
    return found;
  }

  function order(input: Input): void {
    const w = activeWindow();
    if (!w) return;
    const step = nextOrders(w.orders, input, deps.settings().instant);
    setWindow({ ...w, orders: step.orders });
    if (step.submit !== null) {
      if (w.node === null) void ask({ type: 'submitAction', action: step.submit });
      else void playVariation(step.submit);
      return;
    }
    const n = step.orders.hover ?? step.orders.pending;
    if (n !== null && !w.previews.has(n)) void preview(w.node, n);
  }

  /** Plays `n` from the position looked at: each side with a choice then picks, the mover first. */
  async function playVariation(n: string): Promise<void> {
    const b = browse.value;
    if (!b) return;
    const look = looking;
    const combat = b.window.previews.get(n) ?? (await preview(b.node, n));
    const now = browse.value;
    if (!combat || !now || looking !== look) return;
    const sides = new Map(combat.pieces.map((p) => [p.id, p.side]));
    const choosing = new Set(combat.options.map((o) => sides.get(o.striker)));
    const mover = now.position.toAct;
    const [first, ...after] = [mover, other(mover)].filter((side) => choosing.has(side));
    if (!first) {
      await explore(now.node, n, [[], []]);
      return;
    }
    const assigning = startAssigning(combat, first);
    browse.value = { ...now, variation: { action: n, combat, after, picks: [[], []], assigning } };
  }

  function assign(input: AssignInput): void {
    const b = browse.value;
    if (b) {
      const v = b.variation;
      if (!v) return;
      const step = nextAssigning(v.assigning, input);
      if (!step.submit) {
        browse.value = { ...b, variation: { ...v, assigning: step.state } };
        return;
      }
      const picks: [readonly Pair[], readonly Pair[]] = [v.picks[0], v.picks[1]];
      picks[index(step.submit.side)] = step.submit.pairs;
      const [next, ...after] = v.after;
      if (next) {
        const assigning = startAssigning(v.combat, next);
        browse.value = { ...b, variation: { ...v, picks, after, assigning } };
      } else void explore(b.node, v.action, picks);
      return;
    }
    const current = assigning.value;
    if (!current) return;
    const step = nextAssigning(current, input);
    assigning.value = step.state;
    if (step.submit) {
      const { side, pairs } = step.submit;
      void ask({ type: 'submitAssignment', side, pairs });
    }
  }

  async function explore(
    node: number,
    action: string,
    pairs: readonly [readonly Pair[], readonly Pair[]],
  ): Promise<void> {
    const reached = await ask({ type: 'explore', node, action, pairs });
    if (reached !== null) await select(reached);
  }

  /** Puts the position `node` of the move tree on the board; the game's own position ends looking back. */
  async function select(node: number): Promise<void> {
    const view = idle();
    if (!view) return;
    looking++;
    if (node === view.tree.main.at(-1) && !pendingTurn(view)) {
      browse.value = null;
      return;
    }
    const look = looking;
    const [position, actions] = await Promise.all([
      ask({ type: 'position', node }),
      ask({ type: 'legalActions', node }),
    ]);
    if (!position || looking !== look) return;
    browse.value = {
      node,
      position: markRaw(position),
      window: openWindow(node, markRaw(actions ?? [])),
      variation: null,
    };
  }

  function back(): void {
    looking++;
    browse.value = null;
  }

  function step(by: -1 | 1): void {
    const view = idle();
    if (!view) return;
    const tip = view.tree.main.at(-1) ?? 0;
    const at = browse.value?.node;
    if (at === undefined) {
      // From the game's own position: back to the position before it, and no further forward.
      const before = pendingTurn(view) ? tip : stepFrom(view.tree, tip, -1);
      if (by < 0 && before !== null) void select(before);
      return;
    }
    const next = stepFrom(view.tree, at, by);
    if (next !== null) void select(next);
    else if (by > 0 && at === tip) back();
  }

  /** The move window's input for a tap: a tile a piece stands on counts as that piece. */
  function tapInput(tap: Tap, board: Board, side: Side, w: MoveWindow): Input {
    const at = tap.kind === 'tile' ? board.pieces.find((p) => p.tile === tap.tile) : undefined;
    const piece = tap.kind === 'piece' ? board.pieces.find((p) => p.id === tap.piece) : at;
    if (piece) return { kind: 'piece', piece: piece.id, own: piece.side === side };
    switch (tap.kind) {
      case 'kite':
        return { kind: 'kite', action: tap.action };
      case 'ghost':
        return { kind: 'ghost' };
      case 'tile': {
        const selected = w.orders.selected;
        const legal = w.actions.some((a) => a.piece === selected && a.to === tap.tile);
        return { kind: 'tile', legal };
      }
      default:
        return { kind: 'empty' };
    }
  }

  /** The drawing of a move window, with `side`'s hoplites taking taps. */
  function moveScene(
    board: Board,
    side: Side,
    w: MoveWindow,
    base: Pick<SceneInput, 'radius' | 'last'>,
  ): Scene {
    const n = w.orders.hover ?? w.orders.pending;
    return draw({
      ...base,
      board,
      hot: side,
      overlay: {
        kind: 'move',
        selected: w.orders.selected,
        actions: w.actions,
        shown: w.actions.find((a) => a.n === n) ?? null,
        lit: n,
        preview: n === null ? null : (w.previews.get(n) ?? null),
        showCombat: deps.settings().preview,
      },
    });
  }

  /** The drawing of a variation's choices: every pick made so far, and the striker choosing now. */
  function variationScene(b: Browse, v: Variation, radius: number): Scene {
    const played = b.window.actions.find((a) => a.n === v.action);
    const from = b.position.pieces.find((p) => p.id === played?.piece)?.tile;
    const last = from && played ? { from, to: played.to } : b.position.last;
    const picks = new Map(v.picks.flat().map(([s, t]) => [s, t]));
    for (const [s, t] of v.assigning.picks) picks.set(s, t);
    const selected = v.assigning.selected;
    const overlay = { kind: 'assign', combat: v.combat, picks, selected } as const;
    return draw({ board: v.combat, radius, last, hot: 'all', overlay });
  }

  const scene = computed<Scene | null>(() => {
    const { view, frame, last } = shown.value;
    if (!view) return null;
    const radius = view.radius;
    const b = browse.value;
    if (b) {
      if (b.variation) return variationScene(b, b.variation, radius);
      const base = { radius, last: b.position.last };
      if (b.position.over) {
        return draw({ ...base, board: b.position, hot: null, overlay: { kind: 'none' } });
      }
      return moveScene(b.position, b.position.toAct, b.window, base);
    }
    if (frame) return draw({ board: frame.board, radius, last, hot: null, overlay: frame.overlay });
    switch (view.stage.kind) {
      case 'move':
        return moveScene(view, view.toAct, live.value, { radius, last });
      case 'assign':
        return draw({
          board: view.stage.combat,
          radius,
          last,
          hot: 'all',
          overlay: {
            kind: 'assign',
            combat: view.stage.combat,
            picks: picksOnBoard(view, assigning.value),
            selected: assigning.value?.selected ?? null,
          },
        });
      default:
        return draw({ board: view, radius, last, hot: null, overlay: { kind: 'none' } });
    }
  });

  /** What to do in a move window: pick a hoplite, pick a corner, then End turn. */
  function windowStatus(side: Side, w: MoveWindow): string {
    const o = w.orders;
    const state = o.pending !== null ? 'pending' : o.selected !== null ? 'selected' : 'none';
    return moveStatus(side, state, deps.settings().preview);
  }

  function assignStatus(a: Assigning): string {
    const left = a.strikers.filter((s) => !a.picks.has(s.striker)).length;
    return phaseStatus({ phase: 'assign', side: a.side, left, strikers: a.strikers.length });
  }

  const status = computed((): string => {
    const { view, frame } = shown.value;
    if (!view) return '';
    const b = browse.value;
    if (b) {
      if (b.variation) return assignStatus(b.variation.assigning);
      const ended = b.position.over;
      if (ended)
        return describeResult(ended.result, ended.reason, view.pointsToWin, view.roundLimit);
      return windowStatus(b.position.toAct, b.window);
    }
    if (frame) {
      const o = frame.overlay;
      switch (o.kind) {
        case 'glide': {
          const side = frame.board.pieces.find((p) => p.id === o.piece)?.side ?? view.toAct;
          return phaseStatus({ phase: 'move', side });
        }
        case 'fallen':
          return phaseStatus({ phase: 'fallen', fallen: o.removed.length });
        case 'reveal':
        case 'damage':
          return phaseStatus({ phase: o.kind });
        default:
          return '';
      }
    }
    switch (view.stage.kind) {
      case 'move':
        return yours(view, view.toAct)
          ? windowStatus(view.toAct, live.value)
          : computerStatus('move');
      case 'assign': {
        if (assigning.value) return assignStatus(assigning.value);
        if (view.you === 'both') return '';
        const at = index(other(view.you));
        const waiting = view.stage.owes[at] && !view.stage.locked[at];
        return waiting ? computerStatus('assign') : '';
      }
      case 'over':
        return over.value?.words ?? '';
      case 'presenting':
        return '';
    }
  });

  /** Each side's lock-in state: while a variation's targets are chosen, while the game's are, and while
   * they are revealed. */
  function lockedIn(): readonly [boolean, boolean] | null {
    const b = browse.value;
    if (b) return b.variation ? [!chooses(b.variation, 'A'), !chooses(b.variation, 'S')] : null;
    const { view, frame } = shown.value;
    const kind = frame?.overlay.kind;
    if (kind === 'reveal' || kind === 'damage') return [true, true];
    return !frame && view?.stage.kind === 'assign' ? view.stage.locked : null;
  }

  const chips = computed((): { side: Side; text: string }[] => {
    const locked = lockedIn();
    if (!locked) return [];
    return (['A', 'S'] as const).map((side, i) => ({
      side,
      text: `${sideName(side)} · ${locked[i] ? 'locked in' : 'choosing'}`,
    }));
  });

  const controls = computed((): Controls => {
    const b = browse.value;
    const w = activeWindow();
    const moving = w !== null;
    const choice = b
      ? (b.variation?.assigning ?? null)
      : idle()?.stage.kind === 'assign'
        ? assigning.value
        : null;
    return {
      endTurn: { shown: moving && !deps.settings().instant, enabled: w?.orders.pending != null },
      cancel: { shown: moving, enabled: w?.orders.selected != null },
      lock: { shown: choice !== null, enabled: choice !== null && complete(choice) },
      undo: {
        shown: !b && shown.value.view?.you === 'both',
        enabled: !b && idle()?.undoable === true,
      },
      back: { shown: b !== null, enabled: b !== null },
    };
  });

  /** The position on the board: the one looked back at, or the game's. */
  const onBoard = (): Position | View | null => browse.value?.position ?? shown.value.view;

  const turn = computed(() => {
    const view = shown.value.view;
    const at = onBoard();
    return view && at && { round: roundOf(at.turn), of: view.roundLimit, side: at.toAct };
  });

  const score = computed(() => {
    const view = shown.value.view;
    const at = onBoard();
    if (!view || !at) return null;
    const count = (side: Side) => at.pieces.filter((p) => p.side === side).length;
    return {
      points: at.points,
      pieces: [count('A'), count('S')] as const,
      toWin: view.pointsToWin,
    };
  });

  /** The move tree for the list: `current` is the position on the board, null for a pending turn. */
  const tree = computed((): { rows: Row[]; current: number | null; pending: string | null } => {
    const view = shown.value.view;
    if (!view) return { rows: [], current: 0, pending: null };
    const pending = pendingTurn(view) ? (view.moves.at(-1) ?? null) : null;
    const game = pending === null ? (view.tree.main.at(-1) ?? 0) : null;
    return { rows: rows(view.tree), current: browse.value?.node ?? game, pending };
  });

  /** Clears everything the last game left, for a new one against `against`. */
  function begin(against: Opponent | null): void {
    present.reset();
    window = null;
    back();
    over.value = null;
    notice.value = null;
    opponent.value = against;
  }

  const browsing = computed((): string | null => {
    const b = browse.value;
    const view = shown.value.view;
    return b && view ? lookingAt(view.tree.nodes[b.node]?.line ?? null) : null;
  });

  return {
    scene,
    status,
    phases: computed(() => {
      const b = browse.value;
      if (b) return phaseClasses(b.variation ? 'assign' : 'move', new Set());
      return phaseClasses(shown.value.phase, shown.value.skipped);
    }),
    chips,
    controls,
    turn,
    score,
    moves: computed(() => shown.value.view?.moves ?? []),
    tree,
    browsing,
    over,
    failed,
    notice,
    /** The game against Diogenes being played, or null in a local test game. */
    opponent,
    /** Starts a local test game, from a position in PPN or from the start. */
    async start(position?: string): Promise<void> {
      begin(null);
      const date = deps.today();
      await ask({
        type: 'newGame',
        config: position === undefined ? { date } : { date, position },
      });
    },
    /** Starts a game against Diogenes, the human playing `human`, with a fresh seed. */
    async startComputer(human: Side, simulations: number): Promise<void> {
      begin({ human, simulations });
      const computer = { human, seed: deps.seed(), simulations };
      await ask({ type: 'newGame', config: { date: deps.today(), computer } });
    },
    tap(tap: Tap): void {
      notice.value = null;
      const b = browse.value;
      if (b) {
        if (b.variation) {
          if (tap.kind === 'piece') assign({ kind: 'piece', piece: tap.piece });
        } else if (!b.position.over) {
          order(tapInput(tap, b.position, b.position.toAct, b.window));
        }
        return;
      }
      const view = idle();
      if (view?.stage.kind === 'move') order(tapInput(tap, view, view.toAct, live.value));
      else if (view?.stage.kind === 'assign' && tap.kind === 'piece') {
        assign({ kind: 'piece', piece: tap.piece });
      }
    },
    hover(action: string | null): void {
      if (activeWindow()) order({ kind: 'hover', action });
    },
    key(key: 'Enter' | 'Escape' | 'ArrowLeft' | 'ArrowRight'): void {
      if (key === 'ArrowLeft' || key === 'ArrowRight') {
        step(key === 'ArrowLeft' ? -1 : 1);
        return;
      }
      if (activeWindow()) order({ kind: key === 'Enter' ? 'submit' : 'escape' });
      else if (browse.value?.variation || idle()?.stage.kind === 'assign') {
        assign({ kind: key === 'Enter' ? 'lock' : 'escape' });
      }
    },
    endTurn: (): void => {
      if (activeWindow()) order({ kind: 'submit' });
    },
    cancel: (): void => {
      if (activeWindow()) order({ kind: 'escape' });
    },
    lockIn: (): void => {
      assign({ kind: 'lock' });
    },
    select,
    back,
    async undo(): Promise<void> {
      await ask({ type: 'undo' });
    },
    async record(): Promise<string> {
      return (await ask({ type: 'exportRecord' })) ?? '';
    },
  };
}
