// What the end-to-end tests share: a page with animations off, and moves made by tapping, as a player does.
import { type Locator, type Page, expect, test } from '@playwright/test';

/** Opens `path` with the animation speed set to Off through the settings the app reads (spec 9.2). */
export async function open(page: Page, path = '/'): Promise<void> {
  await page.addInitScript(() => {
    localStorage.setItem('phalanx.settings', JSON.stringify({ speed: 'off' }));
  });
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

/** Waits until `side` may move. */
export async function waitForMove(page: Page, side: 'Athens' | 'Sparta'): Promise<void> {
  const possessive = side === 'Athens' ? 'Athens’' : 'Sparta’s';
  await expect(page.locator('.say')).toHaveText(`${possessive} move. Tap one of your hoplites.`);
}
