// The game starts and plays in every browser on the list, and by touch on a tablet (spec 9.8).
import { expect, test } from '@playwright/test';

import { open, play, press, waitForMove } from './support';

test('starts a local game and plays a move @smoke', async ({ page }) => {
  await open(page);
  await press(page.getByRole('button', { name: 'Local test game' }));
  await waitForMove(page, 'Athens');
  await expect(page.locator('.board g.glyph')).toHaveCount(22);
  await press(page.locator('.board g.glyph[data-piece][data-tile="c2"]'));
  // 13 corner targets of one tile, and 21 of its two-tile steps (spec 3.4).
  await expect(page.locator('.board polygon.kite')).toHaveCount(34);
  // Athens' choices are drawn in Athens' blue, and Sparta's below in Sparta's red (design-m2-m3 7.1).
  const legal = page.locator('.board polygon.tile.legal').first();
  await expect(legal).toHaveCSS('stroke', 'rgb(27, 87, 150)');
  await expect(legal).toHaveCSS('fill', 'rgb(220, 232, 245)');
  await press(page.locator('.board polygon.kite[data-action="c2-c3:N"]'));
  await press(page.getByRole('button', { name: 'End turn' }));
  await waitForMove(page, 'Sparta');
  await expect(page.locator('.move-list li')).toHaveText(['Start', '1. c2-c3:N']);
  await expect(page.locator('.board polygon.last')).toHaveCount(2);
  await press(page.locator('.board g.glyph[data-piece][data-tile="g8"]'));
  await expect(legal).toHaveCSS('stroke', 'rgb(164, 38, 46)');
  await expect(legal).toHaveCSS('fill', 'rgb(246, 222, 223)');
  await expect(page.locator('.board polygon.chev').first()).toHaveCSS('fill', 'rgb(164, 38, 46)');
});

test('starts from a position in the address, and ends the game @smoke', async ({ page }) => {
  await open(page, `/?ppn=${encodeURIComponent('A M 7 0-0 AHe6N4 SHe5S2')}`);
  await waitForMove(page, 'Athens');
  await play(page, 'e6:S');
  await expect(page.getByRole('dialog').getByRole('heading')).toHaveText(
    'Athens destroyed Sparta’s last hoplite',
  );
  // The result has the focus, and the game behind it is out of reach until it is closed.
  await expect(page.getByRole('dialog')).toBeFocused();
  await expect(page.locator('.play')).toHaveAttribute('inert', '');
  await press(page.getByRole('button', { name: 'Look over the game' }));
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.locator('.play')).not.toHaveAttribute('inert');
  await expect(page.locator('.move-list li')).toHaveText(['Start', '7. e6:S xe5']);
});
