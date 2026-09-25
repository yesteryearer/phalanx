
(function (root) {
  'use strict';
  const S = 34;
  const R3 = Math.sqrt(3);
  const D2R = Math.PI / 180;

  // Pointy-top hex tiles in axial coordinates. Screen angles in degrees, y down,
  // so angles grow clockwise: 0 = right, 90 = down, 270 = up.
  const M = {
    center: (q, r) => [S * R3 * (q + r / 2), S * 1.5 * r],
    cornerDeg: i => 60 * i - 30,
    dirs: [[1, 0, 0], [0, 1, 60], [-1, 1, 120], [-1, 0, 180], [0, -1, 240], [1, -1, 300]]
  };
  const FACING = f => (((270 + 60 * f) % 360) + 360) % 360;   // corner facings, 0 = up, clockwise
  const rel = (a, phi) => ((((a - phi + 180) % 360) + 360) % 360) - 180;
  const key = (q, r) => q + ',' + r;

  const VARIANTS = {
    none: { label: 'No bonus', type: null, stack: false },
    atk: { label: '+1 attack', type: 'atk', stack: false },
    atk2: { label: '+1 attack per side', type: 'atk', stack: true },
    arm: { label: '+1 armor', type: 'arm', stack: false },
    arm2: { label: '+1 armor per side', type: 'arm', stack: true }
  };
  const VORDER = ['none', 'atk', 'atk2', 'arm', 'arm2'];

  function dirAngle(from, to) {
    const d = M.dirs.find(([dq, dr]) => dq === to.q - from.q && dr === to.r - from.r);
    return d ? d[2] : null;
  }
  // Where a strike from `att` lands on `def`, seen from the defender.
  function hitSide(def, att) {
    const d = rel(dirAngle(def, att), FACING(def.f));
    if (Math.abs(d) === 30) return 'front';
    if (d === -90) return 'left';
    if (d === 90) return 'right';
    return 'rear';
  }
  // Optional rule variants for experiments (defaults = the rules as decided on 2026-09-25):
  //   PHALANX_RULES.ladder: 'handed' (front/left +1, right 0, rear -1) or 'symmetric' (front +1, sides 0, rear -1)
  //   PHALANX_RULES.sidesCanBlock: with 'symmetric', whether side strikes can be stopped at 0
  const RULES = (typeof globalThis !== 'undefined' && globalThis.PHALANX_RULES) || {};
  function effArmor(side, armor) {
    if (RULES.ladder === 'symmetric') {
      if (side === 'front') return armor + 1;
      if (side === 'left' || side === 'right') return armor;
      return Math.max(0, armor - 1);
    }
    if (side === 'front' || side === 'left') return armor + 1;
    if (side === 'right') return armor;
    return Math.max(0, armor - 1);
  }
  // Friends on the tiles directly left and right, facing the same way: a wall.
  function sideNeighbours(u, at) {
    const phi = FACING(u.f);
    let n = 0;
    for (const [dq, dr, a] of M.dirs) {
      const d = rel(a, phi);
      if (d !== -90 && d !== 90) continue;
      const v = at.get(key(u.q + dq, u.r + dr));
      if (v && v.team === u.team && v.f === u.f) n++;
    }
    return n;
  }
  function bonusFor(variant, n) {
    const V = VARIANTS[variant];
    if (!V.type) return { atk: 0, arm: 0 };
    const b = V.stack ? n : (n > 0 ? 1 : 0);
    return V.type === 'atk' ? { atk: b, arm: 0 } : { atk: 0, arm: b };
  }
  function bonusOf(u, at, variant) { return bonusFor(variant, sideNeighbours(u, at)); }
  function floorDamage(raw, side, ganged) {
    if (RULES.noGang) ganged = false;             // experiment: remove the two-or-more-strikes rule
    let exposed;
    if (RULES.ladder === 'symmetric') exposed = RULES.sidesCanBlock ? side === 'rear' : side !== 'front';
    else exposed = side === 'right' || side === 'rear';
    return exposed || ganged ? Math.max(1, raw) : Math.max(0, raw);
  }
  function frontEnemies(u, at) {
    const phi = FACING(u.f);
    const out = { L: null, R: null };
    for (const [dq, dr, a] of M.dirs) {
      const d = rel(a, phi);
      const v = at.get(key(u.q + dq, u.r + dr));
      if (!v || v.team === u.team) continue;
      if (d === -30) out.L = v;
      else if (d === 30) out.R = v;
    }
    return out;
  }
  function evaluate(choices, at, variant, st) {
    const count = new Map();
    for (const c of choices) count.set(c.def, (count.get(c.def) || 0) + 1);
    const dmgTo = new Map();
    let total = 0, spear = 0;
    const strikes = choices.map(c => {
      const side = hitSide(c.def, c.att);
      const atk = st.A + bonusOf(c.att, at, variant).atk;
      const arm = st.R + bonusOf(c.def, at, variant).arm;
      const dmg = floorDamage(atk - effArmor(side, arm), side, count.get(c.def) >= 2);
      total += dmg;
      if (c.spear) spear++;
      dmgTo.set(c.def, (dmgTo.get(c.def) || 0) + dmg);
      return { att: c.att, def: c.def, side, dmg };
    });
    let kills = 0;
    for (const [d, x] of dmgTo) if (d.hp - x <= 0) kills++;
    return { strikes, kills, total, spear };
  }
  // Each side reads its own hoplites from its own left to its own right, so equally good
  // choices are broken the same way for both sides and mirrored positions stay mirrored.
  const FRAME = { you: 270, foe: 90 };      // the way each side's army faces
  function ownOrder(team) {
    const r = (FRAME[team] + 90) * D2R, f = FRAME[team] * D2R;
    const proj = (u, a) => { const [x, y] = M.center(u.q, u.r); return x * Math.cos(a) + y * Math.sin(a); };
    return (a, b) => {
      const d = proj(a.u, r) - proj(b.u, r);
      return Math.abs(d) > 1e-6 ? d : proj(a.u, f) - proj(b.u, f);
    };
  }
  // A side's targets for one combat. Damage to the enemy depends only on this side's
  // own choices, so each side can be optimised on its own.
  function chooseTargets(team, units, at, variant, st, policy) {
    const fixed = [], flex = [];
    for (const u of units) {
      if (u.team !== team) continue;
      const fe = frontEnemies(u, at);
      if (fe.L && fe.R) flex.push({ u, L: fe.L, R: fe.R });
      else if (fe.L || fe.R) fixed.push({ att: u, def: fe.L || fe.R, spear: !!fe.R });
    }
    flex.sort(ownOrder(team));
    if (policy === 'spear' || !flex.length) {
      return evaluate(fixed.concat(flex.map(x => ({ att: x.u, def: x.R, spear: true }))), at, variant, st).strikes;
    }
    let best = null;
    for (let mask = 0; mask < (1 << flex.length); mask++) {
      const ch = fixed.slice();
      flex.forEach((x, i) => {
        const left = (mask >> i) & 1;
        ch.push({ att: x.u, def: left ? x.L : x.R, spear: !left });
      });
      const ev = evaluate(ch, at, variant, st);
      if (!best || ev.kills > best.kills ||
          (ev.kills === best.kills && (ev.total > best.total ||
          (ev.total === best.total && ev.spear > best.spear)))) best = ev;
    }
    return best.strikes;
  }
  function combat(units, variant, st, policy) {
    const at = new Map(units.map(u => [key(u.q, u.r), u]));
    return chooseTargets('you', units, at, variant, st, policy)
      .concat(chooseTargets('foe', units, at, variant, st, policy));
  }
  function snapshot(units) {
    const o = {};
    for (const u of units) o[u.id] = { id: u.id, q: u.q, r: u.r, f: u.f, team: u.team, hp: u.hp };
    return o;
  }
  function simulate(fight, variant, st, policy, record) {
    let units = fight.units.map(u => Object.assign({}, u, { hp: st.H }));
    const n0 = units.filter(u => u.team === 'you').length, m0 = units.length - n0;
    const deaths = [], history = [];
    let end = 'cap', endC = 0;
    for (let c = 1; c <= 400; c++) {
      const strikes = combat(units, variant, st, policy);
      if (!strikes.length) { end = 'no-contact'; break; }
      const pre = record ? snapshot(units) : null;
      const plain = record ? strikes.map(s => ({ att: s.att.id, def: s.def.id, dmg: s.dmg })) : null;
      if (strikes.every(s => s.dmg === 0)) {
        end = 'deadlock';
        if (record) history.push({ c, pre, strikes: plain, stuck: true });
        break;
      }
      for (const s of strikes) s.def.hp -= s.dmg;
      const dead = units.filter(u => u.hp <= 0);
      for (const u of dead) deaths.push({ id: u.id, team: u.team, c });
      if (record) history.push({ c, pre, strikes: plain, post: snapshot(units), dead: dead.map(u => u.id) });
      units = units.filter(u => u.hp > 0);
      endC = c;
      if (!units.some(u => u.team === 'you') || !units.some(u => u.team === 'foe')) { end = 'wiped'; break; }
    }
    return {
      n0, m0, deaths, end, endC, history, final: units,
      stuck: end === 'deadlock' && endC === 0,
      left: { you: units.filter(u => u.team === 'you').length, foe: units.filter(u => u.team === 'foe').length }
    };
  }

  const cmb = c => `${c} combat${c === 1 ? '' : 's'}`;
  const rds = c => {
    if (c === 1) return 'half a round';
    const r = c / 2;
    return Number.isInteger(r) ? `${r} round${r === 1 ? '' : 's'}` : `${Math.floor(r)}½ rounds`;
  };
  function describe(res) {
    if (res.stuck) return { long: 'Deadlock from the start. No strike does any damage, so nothing changes until someone moves.', short: 'Deadlock', dead: true };
    if (!res.deaths.length) return { long: 'Damage trickles in, but no one falls.', short: 'No falls', dead: false };
    const yl = res.deaths.filter(d => d.team === 'you').length;
    const fl = res.deaths.filter(d => d.team === 'foe').length;
    const first = Math.min(...res.deaths.map(d => d.c));
    if (res.end === 'wiped' && res.left.foe === 0 && yl === 0) {
      return {
        long: `${res.m0 === 1 ? 'The attacker falls' : 'The enemy is wiped out'} after ${cmb(res.endC)} (${rds(res.endC)}), and you lose no one.`,
        short: `Enemy wiped by ${res.endC}, you lose none`, dead: false
      };
    }
    if (res.end === 'wiped' && res.left.you === 0 && fl === 0) {
      return {
        long: `Your hoplites are wiped out after ${cmb(res.endC)} (${rds(res.endC)}), and the enemy loses no one.`,
        short: `You wiped by ${res.endC}, enemy loses none`, dead: false
      };
    }
    let tail = '', shortTail = '';
    if (res.end === 'deadlock') { tail = ' Then the survivors can’t hurt each other.'; shortTail = ', then stuck'; }
    else if (res.end === 'no-contact') { tail = ' Then no one is left in reach.'; shortTail = ', then apart'; }
    else if (res.end === 'wiped') {
      if (res.left.you === 0 && res.left.foe === 0) tail = ' Both sides are wiped out.';
      else if (res.left.you === 0) tail = ' Your side is wiped out.';
      else tail = ' The enemy is wiped out.';
    }
    return {
      long: `First fall after ${cmb(first)}. By combat ${res.endC} you have lost ${yl} of ${res.n0} and the enemy ${fl} of ${res.m0}.${tail}`,
      short: `You −${yl} · enemy −${fl} by ${res.endC}${shortTail}`,
      dead: false
    };
  }

  const line = (team, qs, r, f) => qs.map(q => ({ id: team[0] + (q < 0 ? 'm' + (-q) : q) + '_' + (r < 0 ? 'm' + (-r) : r), q, r, f, team }));
  const FIGHTS = [
    {
      id: 'f1', title: 'Wall against wall',
      text: 'Two walls of five meet head-on.',
      units: line('you', [-2, -1, 0, 1, 2], 0, 0).concat(line('foe', [-2, -1, 0, 1, 2], -1, 3))
    },
    {
      id: 'f2', title: 'A lone attacker',
      text: 'A single Spartan attacks the front of a wall of three.',
      units: line('you', [-1, 0, 1], 0, 0).concat([{ id: 'eL', q: 0, r: -1, f: 3, team: 'foe' }])
    },
    {
      id: 'f3', title: 'Flanked on the right',
      text: 'Two walls of three meet, and a fourth Spartan strikes the open spear side at the right end.',
      units: line('you', [-1, 0, 1], 0, 0).concat(line('foe', [-1, 0, 1], -1, 3), [{ id: 'eF', q: 2, r: 0, f: 5, team: 'foe' }])
    },
    {
      id: 'f4', title: 'An enemy behind',
      text: 'Two walls of three meet, and a fourth Spartan strikes the wall from behind.',
      units: line('you', [-1, 0, 1], 0, 0).concat(line('foe', [-1, 0, 1], -1, 3), [{ id: 'eB', q: 0, r: 1, f: 0, team: 'foe' }])
    }
  ];

  root.PhalanxCore = {
    S, R3, D2R, M, FACING, rel, key, VARIANTS, VORDER, FIGHTS,
    hitSide, effArmor, sideNeighbours, bonusFor, bonusOf, floorDamage, frontEnemies,
    combat, simulate, describe, cmb, rds
  };
})(typeof window !== 'undefined' ? window : globalThis);
