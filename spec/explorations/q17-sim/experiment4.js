load('sim.js');
const boards = { small: { Rb: 4, N: 6, row: 3 }, large: { Rb: 5, N: 7, row: 4 } };
const profiles = { cautious: 0, aggressive: 0.6 };
function wilson(k, n) { if (!n) return [0, 0]; const z = 1.96, p = k / n, d = 1 + z * z / n, c = (p + z * z / (2 * n)) / d, h = (z * Math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))) / d; return [Math.round(100 * (c - h)), Math.round(100 * (c + h))]; }
const summary = [], perGame = [];
for (const [bname, b] of Object.entries(boards)) for (const [pname, aggr] of Object.entries(profiles)) {
  const m = { win: 'annihilationShrinkFair', maxRounds: 60, shrink: { start: 12, every: 3 } };
  const cfg = Object.assign({ st: { A: 3, R: 2, H: 6 }, variant: 'atk', temp: 1.5, aggr }, b, m);
  const G = 100, games = [];
  for (let g = 0; g < G; g++) {
    const seed = 5000 + g, first = g % 2 === 0 ? 'you' : 'foe';
    const x = Sim.playGame(cfg, seed, first);
    games.push(x);
    perGame.push({ mode: 'E3b_annihilation_shrink_fair', board: bname, profile: pname, seed, first, winner: x.winner, reason: x.reason, plies: x.plies, kills: x.kills, flips: x.flips, pts: x.points });
  }
  const dec = games.filter(x => x.winner !== 'draw'), fw = dec.filter(x => x.winner === x.first).length;
  const rounds = games.map(x => x.plies / 2).sort((a, c) => a - c);
  const r = { mode: 'E3b_annihilation_shrink_fair', board: bname, profile: pname, n: G,
    drawPct: Math.round(100 * (G - dec.length) / G), firstMoverWinPct: dec.length ? Math.round(100 * fw / dec.length) : null, firstMoverCI: wilson(fw, dec.length),
    meanRounds: +(rounds.reduce((a, c) => a + c, 0) / G).toFixed(1), p10: rounds[10], median: rounds[50], p90: rounds[90],
    capPct: Math.round(100 * games.filter(x => x.plies >= 120).length / G), meanKills: +(games.reduce((a, c) => a + c.kills, 0) / G).toFixed(1),
    meanFlips: 0, stallPct: Math.round(100 * games.filter(x => x.stallShare !== null).reduce((a, c) => a + c.stallShare, 0) / Math.max(1, games.filter(x => x.stallShare !== null).length)),
    reasons: games.reduce((o, x) => { o[x.reason] = (o[x.reason] || 0) + 1; return o; }, {}) };
  summary.push(r);
  print(`E3b fair shrink ${bname.padEnd(6)} ${pname.padEnd(10)} draws ${r.drawPct}% | 1st-mover ${r.firstMoverWinPct}% [${r.firstMoverCI.join('-')}] | rounds ${r.meanRounds} (p10 ${r.p10}, med ${r.median}, p90 ${r.p90}) | kills ${r.meanKills} | ${JSON.stringify(r.reasons)}`);
}
print('SUMMARY ' + JSON.stringify(summary));
print('GAMES ' + JSON.stringify(perGame));
