// Baseline for the v1 computer player: the one-move player against a player that picks uniformly among
// legal moves (both still pick combat targets by the simulator's best-target rule). v1 rules throughout.
globalThis.PHALANX_RULES = { ladder: 'symmetric', sidesCanBlock: false, noGang: true };
load('sim.js');
const orig = chooseMove;
chooseMove = function (s, R) {
  if (s.toMove === globalThis.RANDOM_SIDE) {
    const moves = Sim.legalMoves(s.units, s.toMove, s.cfg.Rb, s.cfg);
    return moves.length ? moves[Math.floor(R() * moves.length)] : null;
  }
  return orig(s, R);
};
for (const aggr of [0, 0.6]) {
  const cfg = { Rb: 4, N: 6, row: 3, st: { A: 3, R: 2, H: 4 }, variant: 'atk', temp: 1.5, aggr, win: 'center', maxRounds: 60,
    moveRule: 'forward', rotateRule: 'any', center: { target: 5, timing: 'hold', contested: true, zone: 'tile' } };
  const G = 200; let w = 0, d = 0; const reasons = {};
  for (let g = 0; g < G; g++) {
    globalThis.RANDOM_SIDE = g % 2 === 0 ? 'foe' : 'you';               // the heuristic player takes each side half the time
    const first = Math.floor(g / 2) % 2 === 0 ? 'you' : 'foe';           // and moves first half the time
    const r = Sim.playGame(cfg, 9000 + g, first);
    const heur = globalThis.RANDOM_SIDE === 'foe' ? 'you' : 'foe';
    if (r.winner === heur) w++; else if (r.winner === 'draw') d++;
    reasons[r.reason] = (reasons[r.reason] || 0) + 1;
  }
  print(`one-move player (aggr ${aggr}) vs random: wins ${w}/${G} (${Math.round(100 * w / G)}%), draws ${d}; endings ${JSON.stringify(reasons)}`);
}
