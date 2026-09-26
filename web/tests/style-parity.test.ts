import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/** A file, by its path from this test. */
const read = (path: string): string => readFileSync(new URL(path, import.meta.url), 'utf8');

// Read straight from the page, as spec/explorations/q28-check does, so the app is always held to what
// the owner saw and chose.
const prototype = read('../../spec/explorations/q28-move-input.html');
const tokens = read('../src/styles/tokens.css');
const board = read('../src/styles/board.css');
const base = read('../src/styles/base.css');

/** The text after the first `start` and before the next `end`. */
function between(text: string, start: string, end: string): string {
  const from = text.indexOf(start);
  const to = text.indexOf(end, from + start.length);
  if (from < 0 || to < 0) throw new Error(`no text between ${start} and ${end}`);
  return text.slice(from + start.length, to);
}

/** Every custom property a block declares, with its value. */
function variables(css: string): Record<string, string> {
  const found: Record<string, string> = {};
  for (const m of css.matchAll(/(--[\w-]+):\s*([^;]+);/g)) found[m[1] ?? ''] = (m[2] ?? '').trim();
  return found;
}

/** CSS without comments, with whitespace normalised. */
const normal = (css: string): string =>
  css
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/\s+/g, ' ')
    .replace(/\s*([{}:;,>])\s*/g, '$1')
    .trim();

/** The top-level blocks of a stylesheet: each rule, and each at-rule with the rules inside it. */
function blocks(css: string): string[] {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, '');
  const out: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}' && --depth === 0) {
      out.push(text.slice(start, i + 1).trim());
      start = i + 1;
    }
  }
  return out;
}

describe('the look is the prototype the owner chose', () => {
  it('has the same fonts and palette, light and dark', () => {
    const light = variables(between(prototype, ':root {', '}'));
    const dark = variables(between(prototype, ':root:not([data-theme="light"]) {', '}'));
    expect([Object.keys(light).length, Object.keys(dark).length]).toEqual([22, 19]);
    expect(variables(between(tokens, ':root {', '}'))).toEqual(light);
    expect(variables(between(tokens, '@media (prefers-color-scheme: dark) {', '\n}'))).toEqual(
      dark,
    );
  });

  it('draws the board and the strike with the same rules, only their speed scaled', () => {
    const drawing = between(prototype, '/* Board drawing */', '@media (max-width: 880px)');
    const unscaled = board.replace(/calc\((\d*\.?\d+s) \* var\(--anim, 1\)\)/g, '$1');
    expect(normal(unscaled)).toBe(normal(drawing));
  });

  it('styles the page and its controls with rules taken from the prototype', () => {
    const page = normal(between(prototype, '<style>\n:root {', '</style>'));
    const rules = blocks(base);
    expect(rules).toHaveLength(35);
    for (const rule of rules) expect(page).toContain(normal(rule));
  });
});
