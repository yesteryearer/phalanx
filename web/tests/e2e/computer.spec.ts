// Games against Diogenes (spec 9.2, M3): the New game screen's choices, the human's move, and Diogenes'
// replies, which it plays by itself. The address fixes its seed.
import { expect, test } from '@playwright/test';

import { open, play, press, waitForMove } from './support';

/** From Home to a game against Diogenes at 3,000 simulations, the human playing `side`. */
async function start(page: Parameters<typeof open>[0], side: 'A' | 'S'): Promise<void> {
  await open(page, '/?seed=7');
  await press(page.getByRole('button', { name: 'Play against Diogenes' }));
  await expect(page.getByRole('heading', { name: 'Against Diogenes' })).toBeVisible();
  await press(page.locator(`label[for="side-${side}"]`));
  await press(page.locator('label[for="strength-3000"]'));
  await press(page.getByRole('button', { name: 'Start' }));
}

test("plays against Diogenes, which answers the human's move by itself @smoke", async ({
  page,
}) => {
  await start(page, 'A');
  await expect(page.locator('.matchup')).toHaveText(
    'You play Athens against Diogenes, at 3,000 simulations a move.',
  );
  await waitForMove(page, 'Athens');
  await play(page, 'c2-c3:N');
  await waitForMove(page, 'Athens');
  await expect(page.locator('.move-list li')).toHaveCount(3);
  await expect(page.locator('.move-list li').nth(1)).toHaveText('1. c2-c3:N');
  await expect(page.getByRole('button', { name: 'Undo' })).toHaveCount(0);
});

test('playing Sparta, the human waits for Diogenes to open as Athens', async ({ page }) => {
  await start(page, 'S');
  await waitForMove(page, 'Sparta');
  await expect(page.locator('.move-list li')).toHaveCount(2);
  // Only Sparta's hoplites take taps: an Athenian shows no corner targets.
  await press(page.locator('.board g.glyph[data-piece][data-tile="a1"]'));
  await expect(page.locator('.board polygon.kite')).toHaveCount(0);
});
