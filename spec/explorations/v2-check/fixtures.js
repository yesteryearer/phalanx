// The rules demo's own answers for every board it shows: the reference data behind the engine's demo
// parity test (spec 11.2). It loads the rules and the boards straight out of the page, so it always
// computes what the page runs, independently of the engine. From this directory:
//   node fixtures.js > ../../../tests/reference/demo.tsv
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
(0, eval)(
  between('// Geometry:', '// Drawing.') +
    between('// Positions:', 'function renderList') +
    ';globalThis.DEMO = { FACING, name, breadth, backers, depth, strikes, tally, START, SCENARIOS, ROTATIONS };',
);
const D = globalThis.DEMO;

const CODES = ['N', 'NE', 'SE', 'S', 'SW', 'NW'];
const GROUP = { front: 'F', side: 'S', rear: 'R' };
// Canonical tile order: rank ascending, then file.
const order = (p) => (5 - p.r) * 16 + p.q;
const tile = (p) => D.name(p.q, p.r);
const halves = (points) => Math.round(points * 2);

const boards = [];
for (const sc of [...D.SCENARIOS, ...D.ROTATIONS]) {
  boards.push([sc.title, sc.pieces]);
  if (sc.compare) boards.push([`${sc.title} (compared)`, sc.compare]);
}

out('# The rules demo\'s boards, as spec/explorations/v2-breadth-depth.html\'s own rules code computes them,');
out('# written by spec/explorations/v2-check/fixtures.js, independently of the engine. Attack is in half-points.');
out('# Columns: title, position, bonuses (tile:breadth/depth), supports (supporter>supported),');
out('# strikes (attacker>defender:<F|S|R><attack>, then ? when its striker chooses), and tallies');
out('# (defender:least/most, each attack,armor,damage; least is - when no strike on it is certain).');
for (const [title, pieces] of boards) {
  const army = (side) => pieces.filter((p) => p.side === side).sort((a, b) => order(a) - order(b));
  const sorted = [...army('A'), ...army('S')];
  const position = 'A C 1 0-0 ' + sorted.map((p) => `${p.side}H${tile(p)}${CODES[p.f]}4`).join(' ');
  const { map, list } = D.strikes(pieces);
  const bonuses = sorted
    .map((p) => [p, D.breadth(map, p).length, halves(D.depth(map, p).value)])
    .filter(([, b, d]) => b + d > 0)
    .map(([p, b, d]) => `${tile(p)}:${b}/${d}`);
  const supports = sorted.flatMap((p) => D.backers(map, p).map((o) => `${tile(o)}>${tile(p)}`)).sort();
  const strikes = list
    .map((s) => `${tile(s.p)}>${tile(s.d)}:${GROUP[s.group]}${halves(s.attack)}${s.maybe ? '?' : ''}`)
    .sort();
  const hit = (r) => (r ? `${halves(r.attack)},${r.armor},${r.damage}` : '-');
  const tallies = D.tally(map, list).map((x) => `${tile(x.d)}:${hit(x.least)}/${hit(x.most)}`).sort();
  out([title, position, bonuses.join(' '), supports.join(' '), strikes.join(' '), tallies.join(' ')].join('\t'));
}
