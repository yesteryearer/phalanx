// The words the game uses (design-m2-m3 W13), kept together so the owner can review them at the visual
// checkpoint (U17). The move-window and combat lines are the prototype's own.

import type { Reason, Result, Side } from '../protocol/types';

export const sideName = (side: Side): string => (side === 'A' ? 'Athens' : 'Sparta');
const other = (side: Side): Side => (side === 'A' ? 'S' : 'A');
const possessive = (side: Side): string => (side === 'A' ? 'Athens’' : 'Sparta’s');

/** A date as the record's Date tag writes it, YYYY-MM-DD, by the local calendar. */
export const isoDate = (d: Date): string =>
  [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, '0')).join('-');

/** The round a turn falls in: Athens and Sparta each move once a round. */
export const roundOf = (turn: number): number => Math.ceil(turn / 2);

/** How the game ended, in words (spec 9.2): for example "Sparta held the centre for 5 points". */
export function describeResult(
  result: Result,
  reason: Reason,
  pointsToWin: number,
  roundLimit: number,
): string {
  if (result === 'D') {
    switch (reason) {
      case 'annihilation':
        return 'A draw: the last hoplites fell together';
      case 'time':
        return 'A draw: both clocks ran out together';
      default:
        return `A draw: level after the ${roundLimit} rounds`;
    }
  }
  const [winner, loser] = [sideName(result), sideName(other(result))];
  switch (reason) {
    case 'centre':
      return `${winner} held the centre for ${pointsToWin} points`;
    case 'annihilation':
      return `${winner} destroyed ${possessive(other(result))} last hoplite`;
    case 'round-limit':
      return `${winner} was ahead when the ${roundLimit} rounds ran out`;
    case 'time':
      return `${loser} ran out of time`;
    case 'resignation':
      return `${loser} resigned`;
  }
}

/** What Diogenes is doing while the human waits for it. */
export const computerStatus = (stage: 'move' | 'assign'): string =>
  stage === 'move' ? 'Diogenes is thinking.' : 'Diogenes is choosing its targets.';

/** Who plays whom in a game against Diogenes, and how hard it searches. */
export const matchup = (human: Side, simulations: number): string =>
  `You play ${sideName(human)} against Diogenes, at ${simulations.toLocaleString('en-US')} simulations a move.`;

/** The result for the human in a game against Diogenes. */
export const verdict = (result: Result, human: Side): string =>
  result === 'D' ? 'A draw.' : result === human ? 'You won.' : 'Diogenes won.';

/** Which position of the move tree is on the board while looking back (spec 9.3). */
export const lookingAt = (line: string | null): string =>
  line === null ? 'Looking at the start of the game.' : `Looking at the position after ${line}.`;

/** What to do in a move window: before selecting, with a hoplite selected, and with a move pending. */
export function moveStatus(
  side: Side,
  state: 'none' | 'selected' | 'pending',
  preview: boolean,
): string {
  switch (state) {
    case 'none':
      return `${possessive(side)} move. Tap one of your hoplites.`;
    case 'selected':
      return 'Tap a corner: the hoplite moves to that tile and faces that way. Corners on its own tile turn it where it stands.';
    case 'pending':
      return preview
        ? 'Ready. The board shows what the combat will do. Press End turn, or pick something else.'
        : 'Ready. Press End turn, or pick something else.';
  }
}

export type PhaseStatus =
  | {
      readonly phase: 'assign';
      readonly side: Side;
      /** Strikers still without a target. */
      readonly left: number;
      readonly strikers: number;
    }
  | { readonly phase: 'move'; readonly side: Side }
  | { readonly phase: 'reveal' | 'damage' }
  | { readonly phase: 'fallen'; readonly fallen: number };

/** What the board shows in a phase of the turn. */
export function phaseStatus(s: PhaseStatus): string {
  switch (s.phase) {
    case 'assign':
      if (s.left === 0) return 'All set. Lock in, and the targets are revealed together.';
      return (
        `${sideName(s.side)} assigns attacks. The highlighted hoplite has an enemy in both front tiles. Tap the one it should strike.` +
        (s.strikers > 1 ? ' Tap another hoplite marked ? to assign it instead.' : '')
      );
    case 'move':
      return `${sideName(s.side)} moves.`;
    case 'reveal':
      return 'Both sides’ targets are revealed. The number on each hoplite is the damage it is about to take.';
    case 'damage':
      return 'Every strike lands at the same moment. Health drops by the number shown.';
    case 'fallen':
      return s.fallen === 1
        ? 'One hoplite has reached 0 health and is removed.'
        : `${s.fallen} hoplites have reached 0 health and are removed.`;
  }
}
