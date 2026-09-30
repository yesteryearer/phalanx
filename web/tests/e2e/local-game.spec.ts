// A local test game from the standard start to game over (spec 12, milestone 2): browser game s176, the
// shortest of the four the engine played (tests/reference/browser-games.tsv), played by tapping, as a
// player would, two-tile steps included. Its record must be the one the engine played.
import { expect, test } from '@playwright/test';

import { open, playTurns, reference } from './support';

const normalDate = (record: string): string => record.replace(/\[Date "[^"]*"\]/, '[Date "?"]');

test('plays browser game s176 to a win on the centre, and copies its record', async ({
  page,
  context,
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const turns = reference('s176');
  expect(turns).toHaveLength(82);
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
      (t.sparta ? ` [${t.sparta}]` : '') +
      (t.marks ? ` ${t.marks}` : ''),
  );
  expect(normalDate(record)).toBe(
    [
      '[Game "Phalanx"]',
      '[Ruleset "phalanx-v4"]',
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
  // A two-tile step from the back row, a turn with a pick and a fall, and the fifth point on the last
  // line (spec 5.4).
  expect([lines[42], lines[63], lines.at(-1)]).toEqual([
    '43. a1-c2:SE [S: d5>d4]',
    '64. e6-e5:NE [A: e4>e5] xd4',
    '82. f7:S +A',
  ]);
});
