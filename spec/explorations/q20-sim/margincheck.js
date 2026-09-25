// Hand-computed checks for the tug-of-war win rule and the quiet-run counter.
load('sim.js');
const W = Sim.WINS.center;
function st(you, foe, margin) {
  const cfg = { N: 1, center: { target: 5, timing: 'hold', contested: true, zone: 'tile', margin } };
  // Both sides keep one hoplite far from the centre, so no one scores during after().
  return { cfg, units: [{ id: 'a', q: 3, r: 0, f: 0, team: 'you', hp: 6 }, { id: 's', q: -3, r: 0, f: 3, team: 'foe', hp: 6 }],
           toMove: 'you', plies: 5, points: { you, foe }, winner: null, reason: null };
}
const cases = [
  [5, 0, 5, 'you'], [4, 0, 5, null], [7, 3, 5, null], [8, 3, 5, 'you'], [2, 7, 5, 'foe'], [3, 7, 4, 'foe'], [3, 6, 4, null],
  [5, 0, undefined, 'you'], [5, 4, undefined, 'you'], [4, 4, undefined, null]
];
let bad = 0;
for (const [y, f, m, want] of cases) {
  const s = st(y, f, m); W.after(s);
  const ok = s.winner === want;
  if (!ok) bad++;
  print(`you ${y} foe ${f} margin ${m === undefined ? '-' : m}: winner ${s.winner} (want ${want}) ${ok ? 'ok' : 'FAIL'}`);
}
print(bad ? `${bad} FAILED` : 'all margin cases pass');
