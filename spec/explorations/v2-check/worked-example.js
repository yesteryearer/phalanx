// The worked example (spec 3.9) under the rules demo's own code, with the centre bonus the page predates
// (spec 3.3, v2.1): a strike from the piece on the centre carries 1 more attack. It prints each case's
// bonuses, strikes and damage ranges, independently of the engine. From this directory:
//   node worked-example.js
// It runs under macOS jsc as well.
const load = typeof read === 'function'
  ? read
  : (file) => require('fs').readFileSync(require('path').join(__dirname, file), 'utf8');
const out = typeof print === 'function' ? print : (line) => console.log(line);

const page = load('../v2-breadth-depth.html');
const between = (from, to) => {
  const i = page.indexOf(from);
  const j = page.indexOf(to, i);
  if (i < 0 || j < 0) throw new Error(`the page has no ${from} … ${to}`);
  return page.slice(i, j);
};
(0, eval)(between('// Geometry:', '// Drawing.') + ';globalThis.DEMO = { name, breadth, depth, strikes, tally };');
const D = globalThis.DEMO;

const CODES = ['N', 'NE', 'SE', 'S', 'SW', 'NW'];
const onCentre = (p) => p.q === 0 && p.r === 0;
const tile = (p) => D.name(p.q, p.r);
const halves = (points) => Math.round(points * 2);
/** The pieces of a position in notation: files from a at q = −4, ranks from 1 at r = 4. */
const pieces = (ppn) =>
  ppn.split(' ').slice(4).map((text) => {
    const [, side, file, rank, facing] = /^([AS])H([a-i])(\d)([NSEW]+)\d+$/.exec(text);
    return { side, q: file.charCodeAt(0) - 101, r: 5 - Number(rank), f: CODES.indexOf(facing) };
  });

const CASES = [
  ['A quiet move (f3:NE)', 'A C 23 1-2 AHb3N4 AHf3NE4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3'],
  ['After g5-g6:NW', 'A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3'],
  ['After g5-g6:SW', 'A C 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6SW4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3'],
  ['After c4-c5:N', 'A C 23 1-2 AHb3N4 AHf3N4 AHd4N3 AHe4N4 AHc5N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3'],
];
for (const [title, ppn] of CASES) {
  const all = pieces(ppn);
  const { map, list } = D.strikes(all);
  for (const s of list) if (onCentre(s.p)) s.attack += 1;
  const bonuses = all
    .map((p) => [p, D.breadth(map, p).length, halves(D.depth(map, p).value) + (onCentre(p) ? 2 : 0)])
    .filter(([, b, a]) => b + a > 0)
    .map(([p, b, a]) => `${tile(p)}:${b}/${a}`);
  const strikes = list.map(
    (s) => `${tile(s.p)}>${tile(s.d)}:${s.group[0].toUpperCase()}${halves(s.attack)}${s.maybe ? '?' : ''}`,
  );
  const ranges = D.tally(map, list)
    .map((x) => `${tile(x.d)} ${x.least ? x.least.damage : 0}-${x.most.damage}`)
    .sort();
  out(`${title}\n  bonuses (tile:breadth/attack): ${bonuses.join(' ')}`);
  out(`  strikes: ${strikes.join(' ')}\n  damage: ${ranges.join(', ')}`);
}
