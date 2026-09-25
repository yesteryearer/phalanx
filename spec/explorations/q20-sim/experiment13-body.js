// Rule audit under the agreed rules (symmetric armor, forward-only steps + free turning in place,
// single-tile contested centre scored at the start of your own turn, kill-all also wins).
// Expects globalThis.EXP_MODE = [name, cfgOverrides] and optional globalThis.EXP_BOARDS.
const boards = globalThis.EXP_BOARDS || { small: { Rb: 4, N: 6, row: 3 }, large: { Rb: 5, N: 7, row: 4 } };
const profiles = { cautious: 0, aggressive: 0.6 };
function wilson(k, n) { if (!n) return [0, 0]; const z = 1.96, p = k / n, d = 1 + z * z / n, c = (p + z * z / (2 * n)) / d, h = (z * Math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))) / d; return [Math.round(100 * (c - h)), Math.round(100 * (c + h))]; }
const pc = (a, b) => (b ? Math.round(100 * a / b) : 0);
const med = xs => { const a = xs.slice().sort((p, q) => p - q); return a.length ? a[Math.floor(a.length / 2)] : null; };
const summary = [];
const [mname, m] = globalThis.EXP_MODE;
for (const [bname, b] of Object.entries(boards)) for (const [pname, aggr] of Object.entries(profiles)) {
  const cfg = Object.assign({ st: { A: 3, R: 2, H: 6 }, variant: 'atk', temp: 1.5, aggr, win: 'center', maxRounds: 60,
    moveRule: 'forward', rotateRule: 'any', center: { target: 5, timing: 'hold', contested: true, zone: 'tile' } }, b, m);
  cfg.center = Object.assign({ target: 5, timing: 'hold', contested: true, zone: 'tile' }, m.center || {});
  const G = 200, games = [];
  for (let g = 0; g < G; g++) games.push(Sim.playGame(cfg, 5000 + g, g % 2 === 0 ? 'you' : 'foe'));
  const dec = games.filter(x => x.winner !== 'draw'), fw = dec.filter(x => x.winner === x.first).length;
  const rounds = games.map(x => x.plies / 2).sort((a, c) => a - c);
  const T = games.reduce((acc, x) => { if (x.T) for (const k in x.T) acc[k] = (acc[k] || 0) + x.T[k]; return acc; }, {});
  const scored = dec.filter(x => x.firstScorer);
  const loser = x => (x.winner === 'you' ? 'foe' : 'you');
  const ptsWins = dec.filter(x => x.reason === 'centre points');
  const contact = games.filter(x => x.firstDamagePly !== null);
  const r = { mode: mname, board: bname, profile: pname, n: G,
    drawPct: pc(G - dec.length, G), firstMoverWinPct: pc(fw, dec.length), firstMoverCI: wilson(fw, dec.length),
    median: rounds[G / 2], p10: rounds[G / 10], p90: rounds[G * 9 / 10],
    over40: pc(games.filter(x => x.plies > 80).length, G),
    capPct: pc(games.filter(x => x.plies >= cfg.maxRounds * 2).length, G),
    limitPct: pc(games.filter(x => /^round limit/.test(x.reason)).length, G),
    pointsPct: pc(ptsWins.length, G), killPathPct: pc(games.filter(x => x.reason === 'annihilation').length, G),
    kills: +(games.reduce((a, c) => a + c.kills, 0) / G).toFixed(1),
    swings: +(games.reduce((a, c) => a + c.flips, 0) / G).toFixed(2),
    comebackPct: pc(scored.filter(x => x.winner !== x.firstScorer).length, scored.length),
    trailedPct: pc(dec.filter(x => x.maxLead[loser(x)] >= 1).length, dec.length),
    trailed2Pct: pc(dec.filter(x => x.maxLead[loser(x)] >= 2).length, dec.length),
    loserPts: +(ptsWins.reduce((a, x) => a + x.points[loser(x)], 0) / Math.max(1, ptsWins.length)).toFixed(1),
    firstContact: med(contact.map(x => Math.ceil(x.firstDamagePly / 2))), noContact: G - contact.length,
    quietPct: Math.round(100 * games.filter(x => x.deadShare !== null).reduce((a, c) => a + c.deadShare, 0) / Math.max(1, games.filter(x => x.deadShare !== null).length)),
    longestQuietMed: med(games.map(x => x.longestQuietAll / 2)),
    quiet10Pct: pc(games.filter(x => x.longestQuietAll >= 20).length, G),
    quiet10ContactPct: pc(games.filter(x => x.longestQuiet >= 20).length, G),
    strikesPerGame: +(T.n / G).toFixed(1), frontPct: pc(T.front, T.n), sidePct: pc(T.side, T.n), rearPct: pc(T.rear, T.n),
    wallPct: pc(T.wall, T.n), gangedPct: pc(T.ganged, T.n), gangSavedPct: pc(T.gangSaved, T.n) };
  summary.push(r);
  print(`${mname.padEnd(18)} ${bname.padEnd(10)} ${pname.padEnd(10)} 1st ${r.firstMoverWinPct}% [${r.firstMoverCI.join('-')}] draw ${r.drawPct}% | med ${r.median} p90 ${r.p90} >40 ${r.over40}% limit ${r.limitPct}% | pts ${r.pointsPct}% kill ${r.killPathPct}% kills ${r.kills} | swings ${r.swings} comeback ${r.comebackPct}% trailed ${r.trailedPct}% (2+ ${r.trailed2Pct}%) loserPts ${r.loserPts} | contact r${r.firstContact} quiet ${r.quietPct}% longestQuiet ${r.longestQuietMed}r >=10r ${r.quiet10Pct}% | strikes ${r.strikesPerGame} F${r.frontPct} S${r.sidePct} R${r.rearPct} wall ${r.wallPct} gang ${r.gangedPct} saved ${r.gangSavedPct}`);
}
print('SUMMARY ' + JSON.stringify(summary));
