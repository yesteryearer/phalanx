// The move tree (spec 9.3), laid out for the move list as a chess analysis board lays out its moves, and
// stepped through with the arrow keys.

import type { Side, Tree } from '../protocol/types';

/** A move in the list. */
export interface Row {
  readonly node: number;
  readonly line: string | null;
  /** The side of each hoplite that fell in the turn, in the order its line's marks name them. */
  readonly fell: readonly Side[];
  /** How deep in variations it sits: 0 on the game's line. */
  readonly depth: number;
  readonly main: boolean;
}

/** Every move of the tree in reading order: the game's line, with each variation indented right after
 * the move it replaces. */
export function rows(tree: Tree): Row[] {
  const children = tree.nodes.map((): number[] => []);
  tree.nodes.forEach((n, i) => {
    if (n.parent !== null) children[n.parent]?.push(i);
  });
  const mainNext = new Map<number, number>();
  tree.main.forEach((node, i) => {
    const next = tree.main[i + 1];
    if (next !== undefined) mainNext.set(node, next);
  });
  const out: Row[] = [];
  // The line on from `from`: its next move, then every other move from the same position, each followed
  // by its own line.
  const walk = (from: number, depth: number, main: boolean): void => {
    let at: number | undefined = from;
    while (at !== undefined) {
      const kids: number[] = children[at] ?? [];
      const next: number | undefined = main ? mainNext.get(at) : kids[0];
      if (next !== undefined) out.push(row(tree, next, depth, main));
      for (const alt of kids) {
        if (alt === next) continue;
        out.push(row(tree, alt, depth + 1, false));
        walk(alt, depth + 1, false);
      }
      at = next;
    }
  };
  walk(0, 0, true);
  return out;
}

const row = (tree: Tree, node: number, depth: number, main: boolean): Row => ({
  node,
  line: tree.nodes[node]?.line ?? null,
  fell: tree.nodes[node]?.fell ?? [],
  depth,
  main,
});

/** The position one move back from `at`, or one on along the line it is in: the game's own line, or a
 * variation's first continuation. */
export function stepFrom(tree: Tree, at: number, by: -1 | 1): number | null {
  const node = tree.nodes[at];
  if (!node) return null;
  if (by < 0) return node.parent;
  const onMain = tree.main.indexOf(at);
  if (onMain >= 0) return tree.main[onMain + 1] ?? null;
  const child = tree.nodes.findIndex((n) => n.parent === at);
  return child < 0 ? null : child;
}
