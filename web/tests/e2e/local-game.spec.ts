// A local test game from the standard start to game over (spec 12, milestone 2): reference game a36,
// played by tapping, as a player would. Its record must be the one the simulator wrote.
import { expect, test } from '@playwright/test';

import { open, playTurns, reference } from './support';

const normalDate = (record: string): string => record.replace(/\[Date "[^"]*"\]/, '[Date "?"]');

test('plays reference game a36 to a win on the centre, and copies its record', async ({
  page,
  context,
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const turns = reference('a36');
  expect(turns).toHaveLength(24);
  await open(page);
  await page.getByRole('button', { name: 'Local test game' }).click();
  await playTurns(page, turns);
  const over = page.getByRole('dialog');
  await expect(over.getByRole('heading')).toHaveText('Athens held the centre for 5 points');
  await over.getByRole('button', { name: 'Copy game record' }).click();
  await expect(over.getByRole('status')).toHaveText('Copied');
  const record = await page.evaluate(() => navigator.clipboard.readText());
  const lines = turns.map(
    (t, i) =>
      `${i + 1}. ${t.action}` +
      (t.athens ? ` [${t.athens}]` : '') +
      (t.sparta ? ` [${t.sparta}]` : ''),
  );
  expect(normalDate(record)).toBe(
    [
      '[Game "Phalanx"]',
      '[Ruleset "phalanx-v1"]',
      '[Date "?"]',
      '[Athens "Human"]',
      '[Sparta "Human"]',
      '[Clock "off"]',
      '[Result "A"]',
      '[Reason "centre"]',
      ...lines,
      '',
    ].join('\n'),
  );
  expect(lines[10]).toBe('11. d4-d5:N [S: e6>d5]');
});
