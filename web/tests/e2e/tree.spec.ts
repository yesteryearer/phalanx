// The move tree in a browser (spec 9.3): look back at any position, branch a variation from it, step with
// the arrow keys, and come back to the game as it was left, its record as played.
import { expect, test } from '@playwright/test';

import { assign, open, play, waitForMove } from './support';

const Q39 =
  'A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3';
const GAME = '23. g5-g6:NW [A: g6>f6] [S: e5>e4]';
const BRANCH = '23. g5-g6:NW [A: g6>g7] [S: e5>d4]';

test('branches from the start of the game and comes back to it', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(page, `/?ppn=${encodeURIComponent(Q39)}`);
  await waitForMove(page, 'Athens');
  await play(page, 'g5-g6:NW');
  await assign(page, 'A: g6>f6');
  await assign(page, 'S: e5>e4');
  await waitForMove(page, 'Sparta');
  const moves = page.locator('.move-list li');
  await expect(moves).toHaveText(['Start', GAME]);
  // Sparta chooses a hoplite in the game before looking back.
  await page.locator('.board g.glyph[data-piece][data-tile="g7"]').click();

  await page.getByRole('button', { name: 'Start' }).click();
  await expect(page.locator('.looking')).toHaveText('Looking at the start of the game.');
  await expect(page.locator('.board g.glyph[data-piece="5"]')).toHaveAttribute('data-tile', 'g5');
  await play(page, 'g5-g6:NW');
  await assign(page, 'A: g6>g7');
  await assign(page, 'S: e5>d4');
  await expect(moves).toHaveText(['Start', GAME, BRANCH]);
  await expect(page.locator('.move-list .variation button')).toHaveClass(/current/);
  await expect(page.locator('.looking')).toHaveText(`Looking at the position after ${BRANCH}.`);
  // e5 takes 1 from d4 and e4 in the branch too, whatever the picks, and lives on 1 (spec 3.9).
  await expect(page.locator('.board g.glyph[data-piece="6"]')).toHaveCount(1);
  await expect(page.locator('.board text.hp[data-hp="6"]')).toHaveText('1');

  await page.keyboard.press('ArrowLeft');
  await expect(page.locator('.move-list .start button')).toHaveClass(/current/);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('.looking')).toHaveCount(0);
  await expect(page.locator('.say')).toHaveText(/^Tap a corner/);
  const side = page.locator('.side');
  await side.getByRole('button', { name: 'Copy game record' }).click();
  await expect(side.getByRole('status')).toHaveText('Copied');
  const record = await page.evaluate(() => navigator.clipboard.readText());
  expect(record.trimEnd().split('\n').at(-1)).toBe(GAME);
});
