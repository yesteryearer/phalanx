load('sim.js');
const boards = { small: { Rb: 4, N: 6, row: 3 }, large: { Rb: 5, N: 7, row: 4 } };
const profiles = { cautious: 0, aggressive: 0.6 };
const modes = {
  E6R_centre_refined_rout: { win: 'center', maxRounds: 60, center: { target: 5, timing: 'hold', contested: true, zone: 'tile', rout: true } }
};
const unusedModes = {
  E4L_centre_as_proposed_locked: { win: 'center', maxRounds: 60, center: { target: 5, timing: 'round', contested: false, zone: 'tile', lockUntil: 6 } },
  E6L_centre_refined_locked:     { win: 'center', maxRounds: 60, center: { target: 5, timing: 'hold', contested: true, zone: 'tile', lockUntil: 6 } },
  E8_single_score:               { win: 'center', maxRounds: 60, center: { target: 7, timing: 'hold', contested: true, zone: 'tile', killPoints: true } }
};
function wilson(k, n) { if (!n) return [0, 0]; const z = 1.96, p = k / n, d = 1 + z * z / n, c = (p + z * z / (2 * n)) / d, h = (z * Math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))) / d; return [Math.round(100 * (c - h)), Math.round(100 * (c + h))]; }
const summary = [];
for (const [mname, m] of Object.entries(modes)) for (const [bname, b] of Object.entries(boards)) for (const [pname, aggr] of Object.entries(profiles)) {
  const cfg = Object.assign({ st: { A: 3, R: 2, H: 6 }, variant: 'atk', temp: 1.5, aggr }, b, m);
  const G = 200, games = [];
  for (let g = 0; g < G; g++) games.push(Sim.playGame(cfg, 5000 + g, g % 2 === 0 ? 'you' : 'foe'));
  const dec = games.filter(x => x.winner !== 'draw'), fw = dec.filter(x => x.winner === x.first).length;
  const rounds = games.map(x => x.plies / 2).sort((a, c) => a - c);
  const r = { mode: mname, board: bname, profile: pname, n: G,
    drawPct: Math.round(100 * (G - dec.length) / G), firstMoverWinPct: dec.length ? Math.round(100 * fw / dec.length) : null, firstMoverCI: wilson(fw, dec.length),
    meanRounds: +(rounds.reduce((a, c) => a + c, 0) / G).toFixed(1), p10: rounds[20], median: rounds[100], p90: rounds[180],
    capPct: Math.round(100 * games.filter(x => x.plies >= 120).length / G), meanKills: +(games.reduce((a, c) => a + c.kills, 0) / G).toFixed(1),
    meanFlips: +(games.reduce((a, c) => a + c.flips, 0) / G).toFixed(2),
    stallPct: Math.round(100 * games.filter(x => x.stallShare !== null).reduce((a, c) => a + c.stallShare, 0) / Math.max(1, games.filter(x => x.stallShare !== null).length)),
    reasons: games.reduce((o, x) => { o[x.reason] = (o[x.reason] || 0) + 1; return o; }, {}) };
  summary.push(r);
  print(`${mname.padEnd(30)} ${bname.padEnd(6)} ${pname.padEnd(10)} draws ${r.drawPct}% | 1st-mover ${r.firstMoverWinPct}% [${r.firstMoverCI.join('-')}] | rounds med ${r.median} (p10 ${r.p10}, p90 ${r.p90}) cap ${r.capPct}% | kills ${r.meanKills} | flips ${r.meanFlips} | ${JSON.stringify(r.reasons)}`);
}
print('SUMMARY ' + JSON.stringify(summary));
