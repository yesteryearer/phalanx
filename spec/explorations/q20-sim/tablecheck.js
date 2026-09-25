// Does "front 0 / side 1 / back 2, +1 if the striker stands in a wall, two or more strikes on one hoplite
// do at least 1 each" reproduce attack 3 / armor 2 with the symmetric armor rules in every case?
globalThis.PHALANX_RULES = { ladder: 'symmetric', sidesCanBlock: false };
load('core.js');
const C = globalThis.PhalanxCore;
const table = { front: 0, left: 1, right: 1, rear: 2 };
let cases = 0, mismatches = [];
for (const side of ['front', 'left', 'right', 'rear'])
  for (const inWall of [false, true])
    for (const ganged of [false, true]) {
      const atk = 3 + (inWall ? 1 : 0), arm = 2;
      const rules = C.floorDamage(atk - C.effArmor(side, arm), side, ganged);
      let simple = table[side] + (inWall ? 1 : 0);
      if (ganged) simple = Math.max(1, simple);
      cases++;
      if (rules !== simple) mismatches.push(`${side} wall=${inWall} ganged=${ganged}: rules ${rules} vs table ${simple}`);
      else print(`  ${side.padEnd(5)} ${inWall ? 'wall ' : 'alone'} ${ganged ? '2+ strikers' : '1 striker  '} -> ${rules}`);
    }
print(`${cases} cases, ${mismatches.length} mismatches`);
mismatches.forEach(m => print('  MISMATCH ' + m));
