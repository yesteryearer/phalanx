load('sim.js');
const boards = { small: { Rb: 4, N: 6, row: 3 }, large: { Rb: 5, N: 7, row: 4 } };
const profiles = { cautious: 0, aggressive: 0.6 };
const modes = {
  E1_annihilation:        { win: 'annihilation', maxRounds: 60, G: 100 },
  E2_annihilation_cap40:  { win: 'annihilationCap', maxRounds: 40, G: 100 },
  E3_annihilation_shrink: { win: 'annihilationShrink', maxRounds: 60, G: 100, shrink: { start: 12, every: 3 } },
  E4_centre_as_proposed:  { win: 'center', maxRounds: 60, G: 200, center: { target: 5, timing: 'round', contested: false, zone: 'tile' } },
  E5_centre_contested:    { win: 'center', maxRounds: 60, G: 200, center: { target: 5, timing: 'round', contested: true, zone: 'tile' } },
  E6_centre_contested_hold: { win: 'center', maxRounds: 60, G: 200, center: { target: 5, timing: 'hold', contested: true, zone: 'tile' } },
  E7_breakthrough:        { win: 'breakthrough', maxRounds: 60, G: 100 }
};
function wilson(k, n) {
  if (!n) return [0, 0];
  const z = 1.96, p = k / n, d = 1 + z * z / n;
  const c = (p + z * z / (2 * n)) / d, h = (z * Math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))) / d;
  return [Math.round(100 * (c - h)), Math.round(100 * (c + h))];
}
const summary = [], perGame = [];
for (const [mname, m] of Object.entries(modes)) for (const [bname, b] of Object.entries(boards)) for (const [pname, aggr] of Object.entries(profiles)) {
  const cfg = Object.assign({ st: { A: 3, R: 2, H: 6 }, variant: 'atk', temp: 1.5, aggr }, b, m);
  const games = [];
  const t0 = Date.now();
  for (let g = 0; g < m.G; g++) {
    const seed = 5000 + g, first = g % 2 === 0 ? 'you' : 'foe';
    const x = Sim.playGame(cfg, seed, first);
    games.push(x);
    perGame.push({ mode: mname, board: bname, profile: pname, seed, first, winner: x.winner, reason: x.reason, plies: x.plies, kills: x.kills, flips: x.flips, pts: x.points });
  }
  const dec = games.filter(x => x.winner !== 'draw');
  const fw = dec.filter(x => x.winner === x.first).length;
  const rounds = games.map(x => x.plies / 2).sort((a, b) => a - b);
  const r = {
    mode: mname, board: bname, profile: pname, n: m.G,
    drawPct: Math.round(100 * (m.G - dec.length) / m.G),
    firstMoverWinPct: dec.length ? Math.round(100 * fw / dec.length) : null,
    firstMoverCI: wilson(fw, dec.length),
    meanRounds: +(rounds.reduce((a, c) => a + c, 0) / m.G).toFixed(1),
    p10: rounds[Math.floor(0.1 * rounds.length)], median: rounds[Math.floor(0.5 * rounds.length)], p90: rounds[Math.floor(0.9 * rounds.length)],
    capPct: Math.round(100 * games.filter(x => x.plies >= cfg.maxRounds * 2).length / m.G),
    meanKills: +(games.reduce((a, c) => a + c.kills, 0) / m.G).toFixed(1),
    meanFlips: +(games.reduce((a, c) => a + c.flips, 0) / m.G).toFixed(2),
    stallPct: Math.round(100 * games.filter(x => x.stallShare !== null).reduce((a, c) => a + c.stallShare, 0) / Math.max(1, games.filter(x => x.stallShare !== null).length)),
    reasons: games.reduce((o, x) => { o[x.reason] = (o[x.reason] || 0) + 1; return o; }, {}),
    secs: Math.round((Date.now() - t0) / 1000)
  };
  summary.push(r);
  print(`${mname.padEnd(25)} ${bname.padEnd(6)} ${pname.padEnd(10)} n=${r.n} draws ${String(r.drawPct).padStart(3)}% | 1st-mover ${r.firstMoverWinPct}% [${r.firstMoverCI.join('-')}] | rounds ${r.meanRounds} (p10 ${r.p10}, med ${r.median}, p90 ${r.p90}) cap ${r.capPct}% | kills ${r.meanKills} | flips ${r.meanFlips} | stall ${r.stallPct}% | ${r.secs}s`);
}
print('SUMMARY ' + JSON.stringify(summary));
print('GAMES ' + JSON.stringify(perGame));
