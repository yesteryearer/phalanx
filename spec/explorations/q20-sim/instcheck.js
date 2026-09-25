// Cross-check the new counters against an independent recount from recorded replay frames.
load('sim.js');
let bad = 0;
for (const [seed, first, aggr, Rb, N, row] of [[5047, 'foe', 0.6, 4, 6, 3], [5000, 'you', 0, 4, 6, 3], [5013, 'foe', 0, 5, 7, 4], [5100, 'you', 0.6, 5, 7, 4]]) {
  const cfg = { Rb, N, row, st: { A: 3, R: 2, H: 6 }, variant: 'atk', temp: 1.5, aggr, win: 'center', maxRounds: 60,
    moveRule: 'forward', rotateRule: 'any', center: { target: 5, timing: 'hold', contested: true, zone: 'tile' } };
  const plain = Sim.playGame(cfg, seed, first);
  const rec = Sim.playGame(Object.assign({}, cfg, { record: true }), seed, first);
  let prev = [0, 0], run = 0, runAll = 0, best = 0, bestAll = 0, contact = false, ly = 0, lf = 0;
  for (const fr of rec.frames) {
    const dmg = fr.strikes.reduce((a, s) => a + s[2], 0);
    const scored = fr.pts[0] + fr.pts[1] !== prev[0] + prev[1];
    if (dmg > 0) contact = true;
    const quiet = dmg === 0 && !scored;
    runAll = quiet ? runAll + 1 : 0; bestAll = Math.max(bestAll, runAll);
    if (contact) { run = quiet ? run + 1 : 0; best = Math.max(best, run); }
    ly = Math.max(ly, fr.pts[0] - fr.pts[1]); lf = Math.max(lf, fr.pts[1] - fr.pts[0]);
    prev = fr.pts;
  }
  const same = plain.plies === rec.plies && plain.winner === rec.winner;
  const ok = same && plain.longestQuietAll === bestAll && plain.longestQuiet === best && plain.maxLead.you === ly && plain.maxLead.foe === lf;
  if (!ok) bad++;
  print(`seed ${seed}: counters quietAll ${plain.longestQuietAll} quiet ${plain.longestQuiet} lead ${plain.maxLead.you}/${plain.maxLead.foe} | recount ${bestAll} ${best} ${ly}/${lf} | ${plain.winner} ${plain.reason} ${plain.plies} plies ${ok ? 'ok' : 'MISMATCH'}`);
}
print(bad ? bad + ' MISMATCHED' : 'all counters match the recount');
