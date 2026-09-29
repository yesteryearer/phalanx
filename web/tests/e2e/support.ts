// What the end-to-end tests share: a page with animations off, moves made by tapping, as a player does,
// and games the engine played to play again.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { type Locator, type Page, expect, test } from '@playwright/test';

/** A turn of a game: the action, then each side's picks, if it had any to make, and the turn's marks
 * (spec 5.4), if it left any. */
export interface Turn {
  readonly action: string;
  readonly athens: string;
  readonly sparta: string;
  readonly marks: string;
}

/** The rows of the seeded games the engine played for these tests (tests/reference/browser-games.tsv,
 * kept by a core test), each split into its columns. */
function rows(): string[][] {
  const file = join(import.meta.dirname, '../../../tests/reference/browser-games.tsv');
  return readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '' && !line.startsWith('#'))
    .map((line) => line.split('\t'));
}

/** Every game's name, in the file's order. */
export function games(): string[] {
  return [...new Set(rows().map(([name = '']) => name))];
}

/** A game's turns. */
export function reference(game: string): Turn[] {
  return rows()
    .filter(([name]) => name === game)
    .map(([, , action = '', athens = '', sparta = '', marks = '']) => ({
      action,
      athens,
      sparta,
      marks,
    }));
}

/** Opens `path` with the animation speed set, Off unless said otherwise, through the settings the app
 * reads (spec 9.2). */
export async function open(page: Page, path = '/', speed: 'normal' | 'off' = 'off'): Promise<void> {
  await page.addInitScript((speed) => {
    localStorage.setItem('phalanx.settings', JSON.stringify({ speed }));
  }, speed);
  await page.goto(path);
}

/** Presses `target` as the device's player would: a tap on a touch screen, a click with a mouse. */
export async function press(target: Locator): Promise<void> {
  await (test.info().project.use.hasTouch ? target.tap() : target.click());
}

/** Plays `action`, in notation, by tapping its hoplite, then its corner target, then End turn. */
export async function play(page: Page, action: string): Promise<void> {
  const from = action.slice(0, 2);
  await press(page.locator(`.board g.glyph[data-piece][data-tile="${from}"]`));
  await press(page.locator(`.board polygon.kite[data-action="${action}"]`));
  await press(page.getByRole('button', { name: 'End turn' }));
}

/** Picks each striker's target (`A: g6>f6 ...`) by tapping it, then locks the picks in. */
export async function assign(page: Page, picks: string): Promise<void> {
  for (const pick of picks.slice(3).split(' ')) {
    const [striker, target] = pick.split('>');
    await press(page.locator(`.board g.glyph[data-piece][data-tile="${striker}"]`));
    await press(page.locator(`.board g.glyph[data-piece][data-tile="${target}"]`));
  }
  await press(page.getByRole('button', { name: 'Lock in' }));
}

/** Plays `turns` from the start: each side's move in turn, then any picks, the mover's first, as a local
 * game asks for them (spec 9.5). */
export async function playTurns(page: Page, turns: readonly Turn[]): Promise<void> {
  for (const [i, turn] of turns.entries()) {
    const athensMoves = i % 2 === 0;
    await waitForMove(page, athensMoves ? 'Athens' : 'Sparta');
    await play(page, turn.action);
    for (const picks of athensMoves ? [turn.athens, turn.sparta] : [turn.sparta, turn.athens]) {
      if (picks) await assign(page, picks);
    }
  }
}

/** Waits until `side` may move. */
export async function waitForMove(page: Page, side: 'Athens' | 'Sparta'): Promise<void> {
  const possessive = side === 'Athens' ? 'Athens’' : 'Sparta’s';
  await expect(page.locator('.say')).toHaveText(`${possessive} move. Tap one of your hoplites.`);
}
