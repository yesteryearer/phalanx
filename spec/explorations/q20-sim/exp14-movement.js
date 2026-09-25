// Movement variants under the final v1 rules (no two-strikes rule, health 4), small board only.
globalThis.PHALANX_RULES = { ladder: 'symmetric', sidesCanBlock: false, noGang: true };
globalThis.EXP_BOARDS = { small: { Rb: 4, N: 6, row: 3 } };
load('sim.js');
const VARIANTS = [
  ['F_any (current)', { moveRule: 'forward', rotateRule: 'any' }],
  ['F_noBack', { moveRule: 'forward', rotateRule: 'noBack' }],
  ['FS_any', { moveRule: 'frontSide', rotateRule: 'any' }],
  ['FS_noBack', { moveRule: 'frontSide', rotateRule: 'noBack' }],
];
for (const [name, rules] of VARIANTS) {
  const cfg = Object.assign({ Rb: 4, N: 6, row: 3, st: { A: 3, R: 2, H: 4 } }, rules);
  const start = Sim.legalMoves(Sim.setup(cfg), 'you', 4, cfg).length;
  print(`${name}: ${start} legal actions at the start`);
  globalThis.EXP_MODE = [name, Object.assign({ st: { A: 3, R: 2, H: 4 } }, rules)];
  load('experiment13-body.js');
}
