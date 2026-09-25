// Loads the rules block straight out of the page, so the check always tests what the page runs.
const html = read('../q28-move-input.html');
(0, eval)(html.match(/<script id="phalanx-rules">([\s\S]*?)<\/script>/)[1]);
const P = globalThis.PhalanxRules;
const START = [
  { id: 'a1', team: 'athens', q: -3, r: 2, f: 0, hp: 4 }, { id: 'a2', team: 'athens', q: -2, r: 1, f: 0, hp: 4 },
  { id: 'a3', team: 'athens', q: -1, r: 1, f: 0, hp: 3 }, { id: 'a4', team: 'athens', q: 0, r: 1, f: 0, hp: 4 },
  { id: 'a5', team: 'athens', q: 2, r: 0, f: 0, hp: 4 }, { id: 'a6', team: 'athens', q: 1, r: 2, f: 0, hp: 4 },
  { id: 's1', team: 'sparta', q: -1, r: -1, f: 3, hp: 4 }, { id: 's2', team: 'sparta', q: 0, r: 0, f: 3, hp: 2 },
  { id: 's3', team: 'sparta', q: 1, r: -1, f: 3, hp: 4 }, { id: 's4', team: 'sparta', q: 2, r: -2, f: 3, hp: 4 },
  { id: 's5', team: 'sparta', q: -2, r: -1, f: 3, hp: 4 }, { id: 's6', team: 'sparta', q: 0, r: -3, f: 3, hp: 3 }
];
let bad = 0;
const eq = (name, got, want) => { const ok = JSON.stringify(got) === JSON.stringify(want); if (!ok) bad++; print(`${ok ? 'ok  ' : 'FAIL'} ${name}: ${JSON.stringify(got)}${ok ? '' : ' want ' + JSON.stringify(want)}`); };
const strikes = units => P.strikeOptions(units).map(o => o.att.id + '>' + o.targets.map(t => `${t.def.id}:${t.side}:${t.dmg}`).join('|')).sort();

eq('board tiles', P.tiles().length, 61);
// a5 at (2,0) facing up: steps to (2,-1) and (3,-1), 4 facings each, plus 5 turns.
const acts = P.legalActions(START, 'a5');
eq('a5 action count', acts.length, 13);
eq('a5 facings at (2,-1)', acts.filter(a => a.q === 2 && a.r === -1).map(a => a.f).sort(), [0, 1, 4, 5]);
eq('a5 facings at (3,-1)', acts.filter(a => a.q === 3 && a.r === -1).map(a => a.f).sort(), [0, 1, 2, 5]);
// Standing position: the wall hits the Spartan on the centre for 1 + 1; it strikes back into shields for 0.
eq('standing strikes', strikes(START), ['a3>s2:front:1', 'a4>s2:front:1', 's2>a4:front:0|a3:front:0'].sort());
// The flank: a5 to (2,-1) facing 210 (f5): choice of s3 (side, 1) or s4 (front, 0); s4 strikes a5's front for 0.
const flank = P.applyAction(START, { id: 'a5', kind: 'step', q: 2, r: -1, f: 5 });
eq('flank strikes', strikes(flank), ['a3>s2:front:1', 'a4>s2:front:1', 'a5>s3:side:1|s4:front:0', 's2>a4:front:0|a3:front:0', 's4>a5:front:0'].sort());
// Facing 150 (f4) instead: a5 strikes s3's side, but s4 now hits a5's side for 1.
const flank4 = P.applyAction(START, { id: 'a5', kind: 'step', q: 2, r: -1, f: 4 });
eq('flank facing 150', strikes(flank4).filter(x => x.includes('a5')), ['a5>s3:side:1', 's4>a5:side:1']);
// Sparta's stand-in: s2 has a4 (its left) or a3, both 0 -> takes its own left, a4.
eq('sparta choice', [...P.bestChoice(flank, 'sparta')], [['s2', 'a4']]);
const res = P.resolveCombat(flank, new Map([['s2', 'a4'], ['a5', 's3']]));
eq('flank result dead', res.dead, ['s2']);
eq('flank result s3 hp', res.after.find(u => u.id === 's3').hp, 3);
// The trap: a2 steps to (-2,0) facing up; the Spartan wall s5+s1 hits its front for 1 each; it can only hit fronts for 0.
const trap = P.applyAction(START, { id: 'a2', kind: 'step', q: -2, r: 0, f: 0 });
eq('trap strikes on a2', strikes(trap).filter(x => x.includes('a2')), ['a2>s5:front:0|s1:front:0', 's1>a2:front:1', 's5>a2:front:1']);
eq('a3 still in a wall after a2 leaves', P.inWall(trap.find(u => u.id === 'a3'), P.indexUnits(trap)), true);
print(bad ? bad + ' FAILED' : 'all prototype rule checks pass');
