load('sim.js');
const cfg = { Rb: 4, N: 6, row: 3, st: { A: 3, R: 2, H: 6 }, variant: 'atk', temp: 1.5, aggr: 0.6, win: 'center', maxRounds: 60, center: { target: 5, timing: 'hold', contested: true, zone: 'tile' } };
const g = Sim.playGame(cfg, 5047, 'foe');
print(`regression (expect foe, centre points, 58 plies, 8 kills): ${g.winner}, ${g.reason}, ${g.plies} plies, ${g.kills} kills`);
