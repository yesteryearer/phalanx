// The messages between the interface and the authority (design-m2-m3 section 3.2). The authority is the
// only source of rules: pieces are referenced by id, and actions travel as the engine's notation.

export type Side = 'A' | 'S';
export type Facing = 0 | 1 | 2 | 3 | 4 | 5;
export type Reason = 'centre' | 'annihilation' | 'round-limit' | 'time' | 'resignation';
export type Result = Side | 'D';

export interface Piece {
  readonly id: number;
  readonly side: Side;
  readonly tile: string;
  readonly facing: Facing;
  readonly health: number;
  /** Front armor from its walls, in points (spec 3.3). */
  readonly breadth: number;
  /** Attack from its supporters and the centre tile, in half-points (spec 3.3). */
  readonly attack: number;
}

export interface Board {
  readonly pieces: readonly Piece[];
  /** Pairs of piece ids forming a wall, left member first, from the core. */
  readonly walls: readonly (readonly [number, number])[];
  /** Pairs of piece ids: a supporter, then the piece it supports, from the core. */
  readonly supports: readonly (readonly [number, number])[];
}

export interface Strike {
  readonly attacker: number;
  readonly defender: number;
  readonly group: 'front' | 'side' | 'rear';
  /** The striker's attack with its depth and, on the centre, the centre's bonus, in half-points. */
  readonly attack: number;
}

/** All the strikes on one piece in a combat, tallied: the damage it takes (spec 3.3). */
export interface Hit {
  readonly defender: number;
  readonly damage: number;
}

/** What an action would lead to: the board after it, and its combat. */
export interface Preview extends Board {
  /** The strikes that will happen whatever the sides choose. */
  readonly strikes: readonly Strike[];
  /** Each striker with two targets, and the strike on each: front-left first. */
  readonly options: readonly {
    readonly striker: number;
    readonly targets: readonly [Strike, Strike];
  }[];
  /** The damage each struck piece can take, over every choice. */
  readonly ranges: readonly {
    readonly defender: number;
    readonly min: number;
    readonly max: number;
  }[];
}

export interface LegalAction {
  /** The action's notation, echoed back to preview or submit it. */
  readonly n: string;
  readonly piece: number;
  /** The tile the piece ends on: its own for a turn in place. */
  readonly to: string;
  readonly facing: Facing;
}

/** A pick: the striker's id, then its target's. */
export type Pair = readonly [striker: number, target: number];

export type Stage =
  | { readonly kind: 'move'; readonly side: Side }
  | { readonly kind: 'presenting' }
  | {
      readonly kind: 'assign';
      /** Whether each side, Athens then Sparta, has a striker with two targets. */
      readonly owes: readonly [boolean, boolean];
      /** Whether each side has locked in, or had nothing to choose. */
      readonly locked: readonly [boolean, boolean];
      /** The picks this viewer may see. */
      readonly commits: readonly [readonly Pair[] | null, readonly Pair[] | null];
      /** The combat being chosen, which both sides may see. */
      readonly combat: Preview;
    }
  | { readonly kind: 'over'; readonly result: Result; readonly reason: Reason };

/** A position of the move tree (spec 9.3): the turn that reached it, as the record writes it, marks and
 * all (spec 5.4). */
export interface TreeNode {
  readonly parent: number | null;
  readonly line: string | null;
  /** The side of each hoplite that fell in the turn, in the order its marks name them. */
  readonly fell: readonly Side[];
}

/** Every position the game reached and every variation tried, with the game's own line through them. */
export interface Tree {
  readonly nodes: readonly TreeNode[];
  /** The positions of the game as played, the start first. */
  readonly main: readonly number[];
}

/** A position of the move tree as it stands. */
export interface Position extends Board {
  readonly turn: number;
  readonly toAct: Side;
  readonly points: readonly [number, number];
  readonly last: { readonly from: string; readonly to: string } | null;
  readonly over: { readonly result: Result; readonly reason: Reason } | null;
}

export interface View extends Board {
  readonly you: Side | 'both';
  readonly radius: number;
  readonly roundLimit: number;
  readonly pointsToWin: number;
  readonly turn: number;
  readonly toAct: Side;
  readonly points: readonly [number, number];
  readonly stage: Stage;
  /** The last move's origin and destination tiles, outlined until the next action (spec 9.6). */
  readonly last: { readonly from: string; readonly to: string } | null;
  /** The game record's turn lines. */
  readonly moves: readonly string[];
  readonly tree: Tree;
  readonly undoable: boolean;
}

export type AuthorityEvent =
  | { readonly type: 'view'; readonly view: View }
  | {
      readonly type: 'played';
      readonly side: Side;
      readonly action: string;
      /** The id of the piece that acted. */
      readonly piece: number;
      /** The board after the action, before any damage. */
      readonly board: Board;
    }
  | {
      readonly type: 'reveal';
      /** Every strike, naming pieces as they stood when it landed. */
      readonly strikes: readonly Strike[];
      /** What each struck piece takes, named the same way. */
      readonly hits: readonly Hit[];
      readonly removed: readonly number[];
      readonly scored: Side | null;
      /** The board after the damage. */
      readonly board: Board;
    }
  | { readonly type: 'gameOver'; readonly result: Result; readonly reason: Reason };

export type ErrorCode =
  | 'bad-request'
  | 'no-game'
  | 'bad-config'
  | 'bad-notation'
  | 'illegal-action'
  | 'wrong-stage'
  | 'not-your-side'
  | 'nothing-to-assign'
  | 'already-locked'
  | 'bad-assignment'
  | 'game-over'
  | 'undo-unavailable'
  | 'nothing-to-undo'
  | 'no-node'
  | 'live-game';

/** A game's setup: its date for the record, a start position in PPN if not the standard one, and in a
 * game against the computer, how Diogenes plays. Without `computer` it is a local test game. */
export interface GameConfig {
  readonly date: string;
  readonly position?: string;
  readonly computer?: ComputerConfig;
}

/** A game against Diogenes: the side the human plays, and Diogenes' seed and budget. */
export interface ComputerConfig {
  readonly human: Side;
  /** A whole number from 0 to 2^53 − 1, drawn afresh for each game. */
  readonly seed: number;
  /** The simulations Diogenes searches for each decision. */
  readonly simulations: number;
}

/** What the interface can ask of the authority. */
export type Call =
  | { readonly type: 'newGame'; readonly config: GameConfig }
  /** The legal actions in the game, or at a position of the move tree. */
  | { readonly type: 'legalActions'; readonly node?: number }
  | { readonly type: 'preview'; readonly action: string; readonly node?: number }
  | { readonly type: 'position'; readonly node: number }
  /** A variation from a position: the action, then Athens' picks and Sparta's. */
  | {
      readonly type: 'explore';
      readonly node: number;
      readonly action: string;
      readonly pairs: readonly [readonly Pair[], readonly Pair[]];
    }
  | { readonly type: 'submitAction'; readonly action: string }
  | { readonly type: 'submitAssignment'; readonly side: Side; readonly pairs: readonly Pair[] }
  | { readonly type: 'presentationDone' }
  | { readonly type: 'undo' }
  | { readonly type: 'exportRecord' };

/** What each call's reply carries. */
export interface Replies {
  readonly newGame: null;
  readonly legalActions: readonly LegalAction[];
  readonly preview: Preview;
  readonly position: Position;
  /** The number of the position the variation reached. */
  readonly explore: number;
  readonly submitAction: null;
  readonly submitAssignment: null;
  readonly presentationDone: null;
  readonly undo: null;
  readonly exportRecord: string;
}

/** A call as posted to the authority, with the id its reply echoes. */
export type Request = Call & { readonly id: number };

export interface AuthorityError {
  readonly code: ErrorCode;
  readonly message: string;
}

export type Reply =
  | { readonly re: number; readonly ok: unknown }
  | { readonly re: number; readonly err: AuthorityError };

/** Everything the authority posts: replies, each followed by the events its request caused. */
export type FromAuthority = Reply | AuthorityEvent;
