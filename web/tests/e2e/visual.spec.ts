// Visual baselines (design-m2-m3 section 5): eight still states of the game in each theme, as the owner
// approved them at the milestone 2 checkpoint. Screenshots differ between systems, so they are compared only
// in CI's pinned Linux container; local runs skip them. The CI workflow's update-baselines run regenerates
// them there.
import { type Page, expect, test } from '@playwright/test';

import { assign, open, play, press, waitForMove } from './support';

test.skip(
  !process.env.CI,
  'visual baselines are compared only in the pinned Linux container in CI',
);

const Q39 =
  'A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3';
const ppn = (position: string): string => `/?ppn=${encodeURIComponent(position)}`;

/** Compares the page with its baseline, the pointer moved off it so that nothing is hovered. */
async function still(page: Page, name: string): Promise<void> {
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot(`${name}.png`);
}

const tap = (page: Page, tile: string) =>
  press(page.locator(`.board g.glyph[data-piece][data-tile="${tile}"]`));

for (const scheme of ['light', 'dark'] as const) {
  test.describe(`the ${scheme} theme`, () => {
    // Tall enough for the whole game screen, so the Game over curtain covers all of it.
    test.use({ colorScheme: scheme, viewport: { width: 1280, height: 1010 } });

    test(`Home @visual`, async ({ page }) => {
      await open(page);
      await expect(page.getByRole('button', { name: 'Local test game' })).toBeVisible();
      await still(page, `home-${scheme}`);
    });

    test(`a new game @visual`, async ({ page }) => {
      await open(page);
      await press(page.getByRole('button', { name: 'Local test game' }));
      await waitForMove(page, 'Athens');
      await still(page, `start-${scheme}`);
    });

    test(`Sparta's move after the last move @visual`, async ({ page }) => {
      await open(page);
      await press(page.getByRole('button', { name: 'Local test game' }));
      await waitForMove(page, 'Athens');
      await play(page, 'c2-c3:N');
      await waitForMove(page, 'Sparta');
      await tap(page, 'f8');
      await press(page.locator('.board polygon.kite[data-action="f8-f7:S"]'));
      // The preview has come once f8's walls are gone from its row: 3 left there, and 4 behind.
      await expect(page.locator('.board line.link.foe')).toHaveCount(7);
      await still(page, `sparta-move-${scheme}`);
    });

    test(`a move previewed @visual`, async ({ page }) => {
      await open(page, ppn(Q39));
      await waitForMove(page, 'Athens');
      await tap(page, 'g5');
      await press(page.locator('.board polygon.kite[data-action="g5-g6:NW"]'));
      await expect(page.locator('.board g.badge')).toHaveCount(6);
      await still(page, `preview-${scheme}`);
    });

    test(`targets being chosen @visual`, async ({ page }) => {
      await open(page, ppn(Q39));
      await waitForMove(page, 'Athens');
      await play(page, 'g5-g6:NW');
      await expect(page.locator('.say')).toHaveText(/^Athens assigns attacks/);
      await still(page, `assigning-${scheme}`);
    });

    test(`a variation looked at in the move tree @visual`, async ({ page }) => {
      await open(page, ppn(Q39));
      await waitForMove(page, 'Athens');
      await play(page, 'g5-g6:NW');
      await assign(page, 'A: g6>f6');
      await assign(page, 'S: e5>e4');
      await waitForMove(page, 'Sparta');
      await press(page.getByRole('button', { name: 'Start' }));
      await play(page, 'g5-g6:NW');
      await assign(page, 'A: g6>g7');
      await assign(page, 'S: e5>d4');
      await expect(page.locator('.looking')).toHaveText(
        'Looking at the position after 23. g5-g6:NW [A: g6>g7] [S: e5>d4].',
      );
      await still(page, `tree-${scheme}`);
    });

    test(`Game over @visual`, async ({ page }) => {
      await open(page, ppn('A M 7 0-0 AHe6N4 SHe5S2'));
      await waitForMove(page, 'Athens');
      await play(page, 'e6:S');
      await expect(page.getByRole('dialog')).toBeFocused();
      await still(page, `game-over-${scheme}`);
    });

    test(`the engine stopped @visual`, async ({ page }) => {
      await page.route('**/*.wasm', (route) => route.abort());
      await open(page, ppn(Q39));
      await expect(page.locator('.curtain [role="alert"]')).toBeVisible();
      await still(page, `engine-stopped-${scheme}`);
    });
  });
}
