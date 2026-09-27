import { describe, expect, it } from 'vitest';

import {
  computerStatus,
  describeResult,
  isoDate,
  lookingAt,
  matchup,
  moveStatus,
  phaseStatus,
  roundOf,
  sideName,
  verdict,
} from './format';

describe('the words the game uses (W13, reviewed by the owner)', () => {
  it('names the sides and counts rounds of two turns', () => {
    expect([sideName('A'), sideName('S')]).toEqual(['Athens', 'Sparta']);
    expect([1, 2, 3, 119, 120].map(roundOf)).toEqual([1, 1, 2, 60, 60]);
  });

  it('speaks for the computer, and says who won (M3)', () => {
    expect(computerStatus('move')).toBe('Diogenes is thinking.');
    expect(computerStatus('assign')).toBe('Diogenes is choosing its targets.');
    expect(matchup('A', 10_000)).toBe(
      'You play Athens against Diogenes, at 10,000 simulations a move.',
    );
    expect(matchup('S', 3_000)).toBe(
      'You play Sparta against Diogenes, at 3,000 simulations a move.',
    );
    expect([verdict('A', 'A'), verdict('S', 'A'), verdict('D', 'S')]).toEqual([
      'You won.',
      'Diogenes won.',
      'A draw.',
    ]);
  });

  it('dates the record by the local calendar', () => {
    expect(isoDate(new Date(2026, 8, 6, 23, 59))).toBe('2026-09-06');
    expect(isoDate(new Date(2027, 0, 1, 0, 0))).toBe('2027-01-01');
  });

  it('says which position of the game is on the board while looking back', () => {
    expect(lookingAt(null)).toBe('Looking at the start of the game.');
    expect(lookingAt('23. g5-g6:NW [A: g6>f6] [S: e5>e4]')).toBe(
      'Looking at the position after 23. g5-g6:NW [A: g6>f6] [S: e5>e4].',
    );
  });

  it('describes every result in words (spec 9.2)', () => {
    expect(describeResult('S', 'centre', 5, 60)).toBe('Sparta held the centre for 5 points');
    expect(describeResult('A', 'annihilation', 5, 60)).toBe(
      'Athens destroyed Sparta’s last hoplite',
    );
    expect(describeResult('A', 'round-limit', 5, 60)).toBe(
      'Athens was ahead when the 60 rounds ran out',
    );
    expect(describeResult('S', 'time', 5, 60)).toBe('Athens ran out of time');
    expect(describeResult('A', 'resignation', 5, 60)).toBe('Sparta resigned');
    expect(describeResult('D', 'round-limit', 5, 60)).toBe('A draw: level after the 60 rounds');
    expect(describeResult('D', 'annihilation', 5, 60)).toBe(
      'A draw: the last hoplites fell together',
    );
    expect(describeResult('D', 'time', 5, 60)).toBe('A draw: both clocks ran out together');
  });

  it('says what to do in a move window, as the prototype does', () => {
    expect(moveStatus('A', 'none', true)).toBe('Athens’ move. Tap one of your hoplites.');
    expect(moveStatus('S', 'none', true)).toBe('Sparta’s move. Tap one of your hoplites.');
    expect(moveStatus('S', 'selected', true)).toBe(
      'Tap a corner: the hoplite moves to that tile and faces that way. Corners on its own tile turn it where it stands.',
    );
    expect(moveStatus('A', 'pending', true)).toBe(
      'Ready. The board shows what the combat will do. Press End turn, or pick something else.',
    );
    expect(moveStatus('A', 'pending', false)).toBe(
      'Ready. Press End turn, or pick something else.',
    );
  });

  it('says what each phase of the combat shows', () => {
    expect(phaseStatus({ phase: 'assign', side: 'S', left: 1, strikers: 2 })).toBe(
      'Sparta assigns attacks. The highlighted hoplite has an enemy in both front tiles. Tap the one it should strike. Tap another hoplite marked ? to assign it instead.',
    );
    expect(phaseStatus({ phase: 'assign', side: 'A', left: 1, strikers: 1 })).toBe(
      'Athens assigns attacks. The highlighted hoplite has an enemy in both front tiles. Tap the one it should strike.',
    );
    expect(phaseStatus({ phase: 'assign', side: 'A', left: 0, strikers: 1 })).toBe(
      'All set. Lock in, and the targets are revealed together.',
    );
    expect(phaseStatus({ phase: 'move', side: 'S' })).toBe('Sparta moves.');
    expect(phaseStatus({ phase: 'reveal' })).toBe(
      'Both sides’ targets are revealed. The number on each hoplite is the damage it is about to take.',
    );
    expect(phaseStatus({ phase: 'damage' })).toBe(
      'Every strike lands at the same moment. Health drops by the number shown.',
    );
    expect(phaseStatus({ phase: 'fallen', fallen: 1 })).toBe(
      'One hoplite has reached 0 health and is removed.',
    );
    expect(phaseStatus({ phase: 'fallen', fallen: 3 })).toBe(
      '3 hoplites have reached 0 health and are removed.',
    );
  });
});
