// Property check: wall against wall is symmetric under the 180-degree rotation that swaps sides,
// so every combat must be mirrored and both sides must lose the same number of hoplites.
load('core.js');
const C = globalThis.PhalanxCore;
const f = C.FIGHTS[0];
const mirror = {};
for (const u of f.units) mirror[u.id] = f.units.find(x => x.q === -u.q && x.r === -1 - u.r).id;
let checked = 0, bad = [];
for (let A = 1; A <= 8; A++) for (let R = 0; R <= 6; R++) for (let H = 1; H <= 12; H++)
for (const v of C.VORDER) for (const policy of ['best', 'spear']) {
  const st = { A, R, H };
  let units = f.units.map(u => Object.assign({}, u, { hp: H }));
  let ok = true;
  for (let c = 1; c <= 60 && ok; c++) {
    const s = C.combat(units, v, st, policy);
    if (!s.length || s.every(x => x.dmg === 0)) break;
    const key = x => `${x.att.id}>${x.def.id}:${x.dmg}`;
    const set = new Set(s.map(key));
    for (const x of s) if (!set.has(`${mirror[x.att.id]}>${mirror[x.def.id]}:${x.dmg}`)) { ok = false; break; }
    for (const x of s) x.def.hp -= x.dmg;
    units = units.filter(u => u.hp > 0);
  }
  const res = C.simulate(f, v, st, policy, false);
  const yl = res.deaths.filter(d => d.team === 'you').length, fl = res.deaths.filter(d => d.team === 'foe').length;
  if (!ok || yl !== fl) bad.push(`A${A} R${R} H${H} ${v} ${policy}: mirrored=${ok} you-${yl} enemy-${fl}`);
  checked++;
}
print(`checked ${checked} combinations, asymmetric: ${bad.length}`);
bad.slice(0, 10).forEach(b => print('  ' + b));
