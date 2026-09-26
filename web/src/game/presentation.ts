// The presentation queue (design-m2-m3 W6, spec 9.6): the authority's events play strictly in order.
// Views apply at once; an action glides; a reveal plays Reveal, Damage and Fallen, each skipped when it
// has nothing to show. When nothing is left to play and the view is presenting, the queue says it is done,
// once per such view, which opens the next decision window. Time comes from an injected clock, and steps
// follow each other exactly, however late a frame arrives.

import type { Overlay } from '../board/scene';
import type { AuthorityEvent, Board, Reason, Result, View } from '../protocol/types';
import type { Phase } from './phases';

export type Speed = 'normal' | 'fast' | 'off';

/** What an animated step draws: the board as it stood, and what happens over it. */
export interface Frame {
  readonly board: Board;
  readonly overlay: Overlay;
}

export interface Shown {
  /** The latest view the queue has reached. */
  readonly view: View | null;
  /** The step playing now, if one is. */
  readonly frame: Frame | null;
  readonly phase: Phase;
  /** The phases of this turn that had nothing to show. */
  readonly skipped: ReadonlySet<Phase>;
  /** The last move's tiles, from the moment it starts to be shown. */
  readonly last: { readonly from: string; readonly to: string } | null;
}

export interface Clock {
  now(): number;
  /** Runs `run` at the next animation frame. */
  frame(run: () => void): void;
}

export interface Presenter {
  /** Queues the events, in order, and plays what it can. */
  push(events: readonly AuthorityEvent[]): void;
  /** Forgets every event, step and view, as for a new game. */
  reset(): void;
}

/** A step of the presentation: its phase, how long it lasts at Normal speed, and what it draws. */
interface Step {
  readonly phase: Phase;
  readonly length: number;
  /** The frame `t` ms into the step, at Normal speed. */
  readonly draw: (t: number, reduced: boolean) => Frame;
  /** What the board is once the step is over. */
  readonly then: Board;
}

/** How long each step lasts at Normal speed (spec 9.6). */
const LENGTH = { move: 250, reveal: 1300, damage: 1500, fallen: 1200 } as const;
const SCALE: Record<Speed, number> = { normal: 1, fast: 0.5, off: 0 };

const boardOf = ({ pieces, walls, supports }: Board): Board => ({ pieces, walls, supports });

/** A queue that plays events on `clock` at the speed `settings` gives when each step starts. */
export function presenter(
  clock: Clock,
  settings: () => { readonly speed: Speed; readonly reduced: boolean },
  on: {
    change(shown: Shown): void;
    done(): void;
    over(result: Result, reason: Reason): void;
  },
): Presenter {
  const queue: AuthorityEvent[] = [];
  const steps: Step[] = [];
  let running: { step: Step; start: number; scale: number; reduced: boolean } | null = null;
  /** When the next step starts: where the last one ended, or the push that woke the queue. */
  let cursor = 0;
  let view: View | null = null;
  let board: Board | null = null;
  let last: Shown['last'] = null;
  let skipped = new Set<Phase>();
  let assigned = false;
  let revealed = false;
  let acknowledged: View | null = null;
  let waiting = false;

  /** Applies an event: at once for a view or the end, or as the steps it plays. */
  function take(event: AuthorityEvent): void {
    switch (event.type) {
      case 'view':
        view = event.view;
        board = boardOf(event.view);
        last = event.view.last;
        if (event.view.stage.kind === 'move') {
          skipped = new Set();
          assigned = false;
          revealed = false;
        }
        if (event.view.stage.kind === 'assign') assigned = true;
        return;
      case 'played': {
        const from = board?.pieces.find((p) => p.id === event.piece);
        const then = boardOf(event.board);
        const to = then.pieces.find((p) => p.id === event.piece);
        if (from && to) last = { from: from.tile, to: to.tile };
        if (!from) {
          board = then;
          return;
        }
        steps.push({
          phase: 'move',
          length: LENGTH.move,
          then,
          draw: (t, reduced) => ({
            board: then,
            overlay: {
              kind: 'glide',
              piece: event.piece,
              from: { tile: from.tile, facing: from.facing },
              k: reduced ? 1 : Math.min(1, t / LENGTH.move),
            },
          }),
        });
        return;
      }
      case 'reveal': {
        const before = board ?? event.board;
        const after = boardOf(event.board);
        revealed = true;
        if (!assigned) skipped.add('assign');
        const { strikes, hits, removed } = event;
        if (strikes.length === 0) {
          skipped.add('reveal');
          skipped.add('damage');
        } else {
          steps.push(
            {
              phase: 'reveal',
              length: LENGTH.reveal,
              then: before,
              draw: () => ({ board: before, overlay: { kind: 'reveal', strikes, hits } }),
            },
            {
              phase: 'damage',
              length: LENGTH.damage,
              then: before,
              draw: (t, reduced) => ({
                board: before,
                overlay: { kind: 'damage', strikes, hits, t, after, reduced },
              }),
            },
          );
        }
        if (removed.length === 0) skipped.add('fallen');
        else {
          steps.push({
            phase: 'fallen',
            length: LENGTH.fallen,
            then: after,
            draw: () => ({ board: before, overlay: { kind: 'fallen', removed, after } }),
          });
        }
        const last = steps.at(-1);
        if (last) steps[steps.length - 1] = { ...last, then: after };
        else board = after;
        return;
      }
      case 'gameOver':
        on.over(event.result, event.reason);
        return;
    }
  }

  function pump(): void {
    const now = clock.now();
    for (;;) {
      if (!running) {
        const event = steps.length === 0 ? queue.shift() : undefined;
        if (event) {
          take(event);
          continue;
        }
        const step = steps.shift();
        if (!step) break;
        const { speed, reduced } = settings();
        running = { step, start: cursor, scale: SCALE[speed], reduced };
      }
      const end = running.start + running.step.length * running.scale;
      if (now < end) break;
      board = running.step.then;
      cursor = end;
      running = null;
    }
    if (running && !waiting) {
      waiting = true;
      clock.frame(() => {
        waiting = false;
        pump();
      });
    }
    if (!running && view?.stage.kind === 'presenting' && acknowledged !== view) {
      acknowledged = view;
      on.done();
    }
    on.change({ view, frame: frameAt(now), phase: phase(), skipped: new Set(skipped), last });
  }

  function frameAt(now: number): Frame | null {
    if (!running) return null;
    const { step, start, scale, reduced } = running;
    return step.draw((now - start) / scale, reduced);
  }

  function phase(): Phase {
    if (running) return running.step.phase;
    switch (view?.stage.kind) {
      case 'assign':
        return 'assign';
      case 'presenting':
        return revealed ? 'next' : 'move';
      case 'over':
        return 'next';
      default:
        return 'move';
    }
  }

  return {
    push(events) {
      if (!running && steps.length === 0 && queue.length === 0) cursor = clock.now();
      queue.push(...events);
      pump();
    },
    reset() {
      queue.length = 0;
      steps.length = 0;
      running = null;
      view = board = last = acknowledged = null;
      skipped = new Set();
      assigned = revealed = false;
      pump();
    },
  };
}
