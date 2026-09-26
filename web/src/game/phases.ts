// The phase bar (spec 9.6): where the turn stands, and which phases had nothing to do.

export type Phase = 'move' | 'assign' | 'reveal' | 'damage' | 'fallen' | 'next';

export const PHASES: readonly Phase[] = ['move', 'assign', 'reveal', 'damage', 'fallen', 'next'];

/** Each phase's classes in the bar: `done` once passed, `now` for the current one, and `skip` for a passed
 * phase that had nothing to do, since empty phases are skipped (the owner's decision). */
export function phaseClasses(current: Phase, skipped: ReadonlySet<Phase>): string[] {
  const at = PHASES.indexOf(current);
  return PHASES.map((phase, k) => {
    const classes: string[] = [];
    if (k < at) classes.push('done');
    if (k === at) classes.push('now');
    if (k < at && skipped.has(phase)) classes.push('skip');
    return classes.join(' ');
  });
}
