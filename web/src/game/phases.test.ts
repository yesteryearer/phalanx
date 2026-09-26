import { describe, expect, it } from 'vitest';

import { type Phase, phaseClasses } from './phases';

describe('the phase bar (W5)', () => {
  it('marks what is done, what is now, and what was skipped', () => {
    expect(phaseClasses('damage', new Set<Phase>(['assign']))).toEqual([
      'done',
      'done skip',
      'done',
      'now',
      '',
      '',
    ]);
  });

  it('marks every empty phase of a quiet turn as skipped', () => {
    const quiet = new Set<Phase>(['assign', 'reveal', 'damage', 'fallen']);
    expect(phaseClasses('next', quiet)).toEqual([
      'done',
      'done skip',
      'done skip',
      'done skip',
      'done skip',
      'now',
    ]);
  });

  it('shows a phase as skipped only once the turn has passed it', () => {
    expect(phaseClasses('move', new Set<Phase>(['assign']))).toEqual(['now', '', '', '', '', '']);
  });
});
