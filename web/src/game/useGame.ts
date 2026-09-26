// The game controller: it talks to the authority, feeds its events to the presentation queue, turns taps
// and keys into orders and assignments, and gives the screen everything it shows as reactive state. The
// authority's messages are held whole in shallow refs and replaced, never made deeply reactive.

import { computed, markRaw, shallowRef } from 'vue';

import { AuthorityRefusal, type Client } from '../authority/client';
import { type Scene, scene as draw } from '../board/scene';
import type { Tap } from '../board/tap';
import type {
  AuthorityEvent,
  Call,
  LegalAction,
  Preview,
  Reason,
  Replies,
  Result,
  Side,
  View,
} from '../protocol/types';
import type { Settings } from '../settings/settings';
import {
  type Assigning,
  complete,
  nextAssigning,
  picksOnBoard,
  startAssigning,
  whoAssigns,
} from './assign';
import { describeResult, moveStatus, phaseStatus, roundOf, sideName } from './format';
import { type Input, NO_ORDERS, type Orders, nextOrders } from './orders';
import { phaseClasses } from './phases';
import { type Clock, type Shown, presenter } from './presentation';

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
}

export interface Over {
  readonly result: Result;
  readonly reason: Reason;
  /** The result in words. */
  readonly words: string;
}

const NOTHING_SHOWN: Shown = {
  view: null,
  frame: null,
  phase: 'move',
  skipped: new Set(),
  last: null,
};

export function useGame(deps: GameDeps) {
  const shown = shallowRef<Shown>(NOTHING_SHOWN);
  const actions = shallowRef<readonly LegalAction[]>([]);
  const orders = shallowRef<Orders>(NO_ORDERS);
  const previews = shallowRef<ReadonlyMap<string, Preview>>(new Map());
  const assigning = shallowRef<Assigning | null>(null);
  const over = shallowRef<Over | null>(null);
  const failed = shallowRef(false);
  const notice = shallowRef<string | null>(null);
  /** The view whose decision window is open: replies meant for an older one are dropped. */
  let window: View | null = null;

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

  /** Opens a decision window when the queue reaches one: a move to choose, or picks to make. */
  function opened({ view, frame }: Shown): void {
    if (!view || frame || view === window) return;
    if (view.stage.kind === 'move') {
      window = view;
      orders.value = NO_ORDERS;
      previews.value = new Map();
      actions.value = [];
      void ask({ type: 'legalActions' }).then((list) => {
        if (list && window === view) actions.value = markRaw(list);
      });
    } else if (view.stage.kind === 'assign') {
      window = view;
      const side = whoAssigns(view);
      assigning.value = side ? startAssigning(view.stage.combat, side) : null;
    }
  }

  const idle = (): View | null => (shown.value.frame ? null : shown.value.view);

  function order(input: Input): void {
    const step = nextOrders(orders.value, input, deps.settings().instant);
    orders.value = step.orders;
    if (step.submit) {
      void ask({ type: 'submitAction', action: step.submit });
      return;
    }
    const n = step.orders.hover ?? step.orders.pending;
    const view = window;
    if (n === null || previews.value.has(n)) return;
    void ask({ type: 'preview', action: n }).then((preview) => {
      if (preview && window === view)
        previews.value = new Map(previews.value).set(n, markRaw(preview));
    });
  }

  function assign(input: Parameters<typeof nextAssigning>[1]): void {
    const current = assigning.value;
    if (!current) return;
    const step = nextAssigning(current, input);
    assigning.value = step.state;
    if (step.submit) {
      const { side, pairs } = step.submit;
      void ask({ type: 'submitAssignment', side, pairs });
    }
  }

  /** The move window's input for a tap: a tile a piece stands on counts as that piece. */
  function tapInput(tap: Tap, view: View): Input {
    const at = tap.kind === 'tile' ? view.pieces.find((p) => p.tile === tap.tile) : undefined;
    const piece = tap.kind === 'piece' ? view.pieces.find((p) => p.id === tap.piece) : at;
    if (piece) return { kind: 'piece', piece: piece.id, own: piece.side === view.toAct };
    switch (tap.kind) {
      case 'kite':
        return { kind: 'kite', action: tap.action };
      case 'ghost':
        return { kind: 'ghost' };
      case 'tile': {
        const selected = orders.value.selected;
        const legal = actions.value.some((a) => a.piece === selected && a.to === tap.tile);
        return { kind: 'tile', legal };
      }
      default:
        return { kind: 'empty' };
    }
  }

  const scene = computed<Scene | null>(() => {
    const { view, frame, last } = shown.value;
    if (!view) return null;
    const radius = view.radius;
    if (frame) return draw({ board: frame.board, radius, last, hot: null, overlay: frame.overlay });
    switch (view.stage.kind) {
      case 'move': {
        const o = orders.value;
        const n = o.hover ?? o.pending;
        return draw({
          board: view,
          radius,
          last,
          hot: view.toAct,
          overlay: {
            kind: 'move',
            selected: o.selected,
            actions: actions.value,
            shown: actions.value.find((a) => a.n === n) ?? null,
            lit: n,
            preview: n === null ? null : (previews.value.get(n) ?? null),
            showCombat: deps.settings().preview,
          },
        });
      }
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

  const status = computed((): string => {
    const { view, frame } = shown.value;
    if (!view) return '';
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
      case 'move': {
        const o = orders.value;
        const state = o.pending !== null ? 'pending' : o.selected !== null ? 'selected' : 'none';
        return moveStatus(view.toAct, state, deps.settings().preview);
      }
      case 'assign': {
        const a = assigning.value;
        if (!a) return '';
        const left = a.strikers.filter((s) => !a.picks.has(s.striker)).length;
        return phaseStatus({ phase: 'assign', side: a.side, left, strikers: a.strikers.length });
      }
      case 'over':
        return over.value?.words ?? '';
      case 'presenting':
        return '';
    }
  });

  const chips = computed((): { side: Side; text: string }[] => {
    const { view, frame } = shown.value;
    const locked: readonly [boolean, boolean] | null =
      frame?.overlay.kind === 'reveal' || frame?.overlay.kind === 'damage'
        ? [true, true]
        : !frame && view?.stage.kind === 'assign'
          ? view.stage.locked
          : null;
    if (!locked) return [];
    return (['A', 'S'] as const).map((side, i) => ({
      side,
      text: `${sideName(side)} · ${locked[i] ? 'locked in' : 'choosing'}`,
    }));
  });

  const controls = computed((): Controls => {
    const view = idle();
    const moving = view?.stage.kind === 'move';
    const a = assigning.value;
    const choosing = view?.stage.kind === 'assign' && a !== null;
    return {
      endTurn: {
        shown: moving && !deps.settings().instant,
        enabled: orders.value.pending !== null,
      },
      cancel: { shown: moving, enabled: orders.value.selected !== null },
      lock: { shown: choosing, enabled: choosing && complete(a) },
      undo: { shown: shown.value.view?.you === 'both', enabled: view?.undoable === true },
    };
  });

  const turn = computed(() => {
    const view = shown.value.view;
    return view && { round: roundOf(view.turn), of: view.roundLimit, side: view.toAct };
  });

  const score = computed(() => {
    const view = shown.value.view;
    if (!view) return null;
    const count = (side: Side) => view.pieces.filter((p) => p.side === side).length;
    return {
      points: view.points,
      pieces: [count('A'), count('S')] as const,
      toWin: view.pointsToWin,
    };
  });

  return {
    scene,
    status,
    phases: computed(() => phaseClasses(shown.value.phase, shown.value.skipped)),
    chips,
    controls,
    turn,
    score,
    moves: computed(() => shown.value.view?.moves ?? []),
    over,
    failed,
    notice,
    /** Starts a local test game, from a position in PPN or from the start. */
    async start(position?: string): Promise<void> {
      present.reset();
      window = null;
      over.value = null;
      notice.value = null;
      const date = deps.today();
      await ask({
        type: 'newGame',
        config: position === undefined ? { date } : { date, position },
      });
    },
    tap(tap: Tap): void {
      const view = idle();
      notice.value = null;
      if (view?.stage.kind === 'move') order(tapInput(tap, view));
      else if (view?.stage.kind === 'assign' && tap.kind === 'piece') {
        assign({ kind: 'piece', piece: tap.piece });
      }
    },
    hover(action: string | null): void {
      if (idle()?.stage.kind === 'move') order({ kind: 'hover', action });
    },
    key(key: 'Enter' | 'Escape'): void {
      const kind = idle()?.stage.kind;
      if (kind === 'move') order({ kind: key === 'Enter' ? 'submit' : 'escape' });
      else if (kind === 'assign') assign({ kind: key === 'Enter' ? 'lock' : 'escape' });
    },
    endTurn: (): void => {
      if (idle()?.stage.kind === 'move') order({ kind: 'submit' });
    },
    cancel: (): void => {
      if (idle()?.stage.kind === 'move') order({ kind: 'escape' });
    },
    lockIn: (): void => {
      assign({ kind: 'lock' });
    },
    async undo(): Promise<void> {
      await ask({ type: 'undo' });
    },
    async record(): Promise<string> {
      return (await ask({ type: 'exportRecord' })) ?? '';
    },
  };
}
