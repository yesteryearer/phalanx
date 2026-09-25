globalThis.PHALANX_RULES = { ladder: 'symmetric', sidesCanBlock: false, noGang: true };
globalThis.EXP_BOARDS = { small: { Rb: 4, N: 6, row: 3 } };
load('sim.js');
const cfg0 = { Rb: 4, N: 6, row: 3, st: { A: 3, R: 2, H: 4 }, moveRule: 'forward', rotateRule: 'any' };
print('F_any: ' + Sim.legalMoves(Sim.setup(cfg0), 'you', 4, cfg0).length + ' legal actions at the start');
globalThis.EXP_MODE = ['F_any', { st: { A: 3, R: 2, H: 4 }, moveRule: 'forward', rotateRule: 'any' }];
load('experiment13-body.js');
