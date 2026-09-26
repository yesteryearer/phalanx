// What the end-to-end tests share: a page with animations off, moves made by tapping, as a player does,
// and the simulator's reference games to play.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { type Locator, type Page, expect, test } from '@playwright/test';

/** A turn of a reference game: the action, then each side's picks, if it had any to make. */
export interface Turn {
  readonly action: string;
  readonly athens: string;
  readonly sparta: string;
}

/** A reference game's turns, from the simulator's data (tests/reference/games.tsv). */
export function reference(game: string): Turn[] {
  const tsv = readFileSync(join(import.meta.dirname, '../../../tests/reference/games.tsv'), 'utf8');
  return tsv
    .split('\n')
    .map((line) => line.split('\t'))
    .filter(([name]) => name === game)
    .map(([, , , action = '', athens = '', sparta = '']) => ({ action, athens, sparta }));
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

/** Plays `turns` from the start: each side's move in turn, then any picks. */
export async function playTurns(page: Page, turns: readonly Turn[]): Promise<void> {
  for (const [i, turn] of turns.entries()) {
    await waitForMove(page, i % 2 === 0 ? 'Athens' : 'Sparta');
    await play(page, turn.action);
    if (turn.athens) await assign(page, turn.athens);
    if (turn.sparta) await assign(page, turn.sparta);
  }
}

/** Waits until `side` may move. */
export async function waitForMove(page: Page, side: 'Athens' | 'Sparta'): Promise<void> {
  const possessive = side === 'Athens' ? 'Athens’' : 'Sparta’s';
  await expect(page.locator('.say')).toHaveText(`${possessive} move. Tap one of your hoplites.`);
}
