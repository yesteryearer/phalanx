load('sim.js');
const base = { Rb: 4, N: 6, row: 3, st: { A: 3, R: 2, H: 6 } };
const u = Sim.setup(base);
const free = Sim.legalMoves(u, 'you', 4, {});
const fwdAny = Sim.legalMoves(u, 'you', 4, { moveRule: 'forward' });
const fwdStep = Sim.legalMoves(u, 'you', 4, { moveRule: 'forward', rotateRule: 'step' });
print(`start position, Athens: free ${free.length}, forward+any-turn ${fwdAny.length}, forward+one-step-turn ${fwdStep.length}`);
// one hoplite in the open, facing up at (0,0): list its forward moves
const lone = [{ id: 'a0', q: 0, r: 0, f: 0, team: 'you', hp: 6 }];
const names = ['up', 'up-right', 'down-right', 'down', 'down-left', 'up-left'];
for (const mv of Sim.legalMoves(lone, 'you', 4, { moveRule: 'forward', rotateRule: 'step' }))
  print(`  -> (${mv.q},${mv.r}) facing ${names[mv.f]}`);
