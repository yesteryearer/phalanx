// Browser timings (spec 11.5), measured on demand by `npm run perf` and recorded in BENCHMARKS.md, never
// asserted; other runs skip them. In each engine: every call to the authority over four reference games,
// from its sending to its reply, and every frame of a combat played at Normal speed.
import {
  type BrowserType,
  type Page,
  chromium,
  expect,
  firefox,
  test,
  webkit,
} from '@playwright/test';

import { assign, open, play, playTurns, reference } from './support';

test.skip(!process.env.PERF, 'measured on demand, by npm run perf');

const ENGINES: readonly BrowserType[] = [chromium, firefox, webkit];
const GAMES = ['a1', 'a2', 'a3', 'a4'];
const Q39 =
  'A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3';

/** The value at `share` of the way through `sorted`, by the nearest-rank method. */
const rank = (sorted: readonly number[], share: number): number =>
  sorted[Math.max(0, Math.ceil(share * sorted.length) - 1)] ?? Number.NaN;

const ms = (n: number): string => `${n.toFixed(1)} ms`;

/** The count, median, 99th percentile and longest of some durations. */
function summary(durations: readonly number[]): string {
  const sorted = [...durations].sort((a, b) => a - b);
  const [median, p99, max] = [rank(sorted, 0.5), rank(sorted, 0.99), rank(sorted, 1)];
  return `${sorted.length} calls, median ${ms(median)}, 99th percentile ${ms(p99)}, longest ${ms(max)}`;
}

/** Waits for the line that says what to do now, however long the presentation before it takes. */
const say = (page: Page, text: string | RegExp) =>
  expect(page.locator('.say')).toHaveText(text, { timeout: 15_000 });

/** Runs `measure` on a fresh page of each engine, and prints what each one reports. */
async function inEachEngine(measure: (page: Page) => Promise<string[]>): Promise<void> {
  const report: string[] = [];
  for (const engine of ENGINES) {
    const browser = await engine.launch();
    const page = await browser.newPage();
    report.push(`${engine.name()} ${browser.version()}`, ...(await measure(page)));
    await browser.close();
  }
  console.log(report.join('\n'));
}

test('times every call to the authority over reference games', async () => {
  test.setTimeout(900_000);
  await inEachEngine(async (page) => {
    await open(page, '/?perf=1');
    await page.getByRole('button', { name: 'Local test game' }).click();
    for (const [i, game] of GAMES.entries()) {
      if (i > 0) await page.getByRole('button', { name: 'Rematch' }).click();
      await playTurns(page, reference(game));
      await expect(page.getByRole('dialog')).toBeVisible();
    }
    const measures = await page.evaluate(() =>
      performance
        .getEntriesByType('measure')
        .filter((m) => m.name.startsWith('authority:'))
        .map((m): [string, number] => [m.name.slice('authority:'.length), m.duration]),
    );
    expect(measures.length).toBeGreaterThan(0);
    const byType = new Map<string, number[]>();
    for (const [type, duration] of measures) {
      byType.set(type, [...(byType.get(type) ?? []), duration]);
    }
    return [
      `  every call in games ${GAMES.join(' ')}: ${summary(measures.map(([, d]) => d))}`,
      ...[...byType]
        .sort(([a], [b]) => a.localeCompare(b))
        .map(([type, durations]) => `    ${type}: ${summary(durations)}`),
    ];
  });
});

test('counts the frames of a combat at Normal speed', async () => {
  test.setTimeout(300_000);
  await inEachEngine(async (page) => {
    await open(page, `/?perf=1&ppn=${encodeURIComponent(Q39)}`, 'normal');
    await say(page, 'Athens’ move. Tap one of your hoplites.');
    await play(page, 'g5-g6:NW');
    await say(page, /^Athens assigns attacks/);
    await assign(page, 'A: g6>f6');
    await say(page, /^Sparta assigns attacks/);
    // Every frame from Sparta's lock-in to the next move window: the reveal, the damage and the fall.
    await page.evaluate(() => {
      const w = window as unknown as { phalanxFrames: number[]; phalanxStop?: boolean };
      w.phalanxFrames = [];
      const tick = (t: number): void => {
        w.phalanxFrames.push(t);
        if (!w.phalanxStop) requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
    await assign(page, 'S: e5>e4');
    await say(page, 'Sparta’s move. Tap one of your hoplites.');
    const frames = await page.evaluate(() => {
      const w = window as unknown as { phalanxFrames: number[]; phalanxStop?: boolean };
      w.phalanxStop = true;
      return w.phalanxFrames;
    });
    const gaps = frames.slice(1).map((t, i) => t - (frames[i] ?? t));
    const span = (frames.at(-1) ?? 0) - (frames[0] ?? 0);
    expect(gaps.length).toBeGreaterThan(0);
    return [
      `  ${frames.length} frames over ${ms(span)}: ${((1000 * gaps.length) / span).toFixed(1)} per second, ` +
        `longest gap ${ms(Math.max(...gaps))}, ${gaps.filter((g) => g > 25).length} gaps over 25 ms`,
    ];
  });
});
