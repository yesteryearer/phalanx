// Phalanx full-game self-play simulator (analysis tool, not project code).
// Reuses the combat rules from the published wall-bonus page (core.js), which were
// checked against hand calculations and a 6,720-case symmetry property test.
load('core.js');
const C = globalThis.PhalanxCore;
const { M, key } = C;

// ---------- utilities ----------
function rng(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6D2B79F5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const other = t => (t === 'you' ? 'foe' : 'you');
const hexDist = (a, b) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
const inside = (Rb, q, r) => Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r)) <= Rb;

// ---------- setup ----------
// Athens ('you') fills a straight row at r = +row facing up; Sparta ('foe') is its 180-degree image.
function setup(cfg) {
  const { Rb, N, row } = cfg;
  const qmin = Math.max(-Rb, -Rb - row), qmax = Math.min(Rb, Rb - row);
  const len = qmax - qmin + 1;
  if (N > len) throw new Error('row too short');
  const start = qmin + Math.floor((len - N) / 2);
  const units = [];
  for (let i = 0; i < N; i++) {
    const q = start + i;
    units.push({ id: 'a' + i, q, r: row, f: 0, team: 'you', hp: cfg.st.H });
    units.push({ id: 's' + i, q: -q, r: -row, f: 3, team: 'foe', hp: cfg.st.H });
  }
  return units;
}

// ---------- rules ----------
// cfg.moveRule: 'free' (default; any neighbouring tile, any facing) or 'forward' (only into one of the two
// front tiles, then any of the four facings that don't point back at the tile it came from).
// cfg.moveRule 'frontSide': also into the two side tiles (never the rear), with the same facing rule.
// cfg.rotateRule: 'any' (default; turn to any other facing), 'step' (one corner, 60 degrees, per move),
// or 'noBack' (any facing except the reverse, 180 degrees).
function legalMoves(units, team, Rb, cfg) {
  const moveRule = (cfg && cfg.moveRule) || 'free', rotateRule = (cfg && cfg.rotateRule) || 'any';
  const occ = new Set(units.map(u => key(u.q, u.r)));
  const out = [];
  for (const u of units) {
    if (u.team !== team) continue;
    const phi = C.FACING(u.f);
    for (const [dq, dr, a] of M.dirs) {
      if (moveRule === 'forward' && Math.abs(C.rel(a, phi)) !== 30) continue;
      if (moveRule === 'frontSide' && ![30, 90].includes(Math.abs(C.rel(a, phi)))) continue;
      const q = u.q + dq, r = u.r + dr;
      if (!inside(Rb, q, r) || occ.has(key(q, r))) continue;
      for (let f = 0; f < 6; f++) {
        if ((moveRule === 'forward' || moveRule === 'frontSide') && Math.abs(C.rel(C.FACING(f), a)) > 90) continue;
        out.push({ id: u.id, q, r, f });
      }
    }
    if (rotateRule === 'none') continue;          // facing only changes as part of a step
    for (let f = 0; f < 6; f++) {
      if (f === u.f) continue;
      if (rotateRule === 'step' && Math.abs(C.rel(C.FACING(f), phi)) !== 60) continue;
      if (rotateRule === 'noBack' && Math.abs(C.rel(C.FACING(f), phi)) === 180) continue;
      out.push({ id: u.id, q: u.q, r: u.r, f });
    }
  }
  return out;
}
// Apply one move, then the combat that follows it. Returns the new units and damage dealt.
function applyTurn(units, mv, cfg) {
  const next = units.map(u => (mv && u.id === mv.id ? Object.assign({}, u, { q: mv.q, r: mv.r, f: mv.f }) : Object.assign({}, u)));
  const strikes = C.combat(next, cfg.variant, cfg.st, 'best');
  // Tallies: where strikes land, how often the wall bonus and the two-or-more-strikes rule matter.
  const tally = { n: strikes.length, front: 0, side: 0, rear: 0, wall: 0, ganged: 0, gangSaved: 0 };
  if (strikes.length) {
    const at = new Map(next.map(u => [key(u.q, u.r), u]));
    const hits = new Map();
    for (const x of strikes) hits.set(x.def, (hits.get(x.def) || 0) + 1);
    for (const x of strikes) {
      if (x.side === 'front') tally.front++; else if (x.side === 'rear') tally.rear++; else tally.side++;
      const inWall = C.bonusOf(x.att, at, cfg.variant).atk > 0;
      if (inWall) tally.wall++;
      if (hits.get(x.def) >= 2) {
        tally.ganged++;
        if (x.side === 'front' && !inWall) tally.gangSaved++;     // would have been stopped at 0 without the rule
      }
    }
  }
  let dmg = 0;
  for (const s of strikes) { s.def.hp -= s.dmg; dmg += s.dmg; }
  return { units: next.filter(u => u.hp > 0), dmg, strikes: strikes.length, tally };
}

// ---------- win conditions ----------
// Each has: after(state) -> mutates state.points / sets state.winner & state.reason; atCap(state).
const CENTER = { q: 0, r: 0 };
const ZONE = [CENTER].concat(M.dirs.map(([dq, dr]) => ({ q: dq, r: dr })));
function count(units, team) { let n = 0; for (const u of units) if (u.team === team) n++; return n; }
function hpSum(units, team) { let n = 0; for (const u of units) if (u.team === team) n += u.hp; return n; }
function occupant(units, t) { const u = units.find(x => x.q === t.q && x.r === t.r); return u ? u.team : null; }
function annihilationCheck(s) {
  const y = count(s.units, 'you'), f = count(s.units, 'foe');
  if (y === 0 && f === 0) { s.winner = 'draw'; s.reason = 'mutual annihilation'; return true; }
  if (f === 0) { s.winner = 'you'; s.reason = 'annihilation'; return true; }
  if (y === 0) { s.winner = 'foe'; s.reason = 'annihilation'; return true; }
  return false;
}
function tiebreakByForces(s, reason) {
  const y = count(s.units, 'you'), f = count(s.units, 'foe');
  if (y !== f) { s.winner = y > f ? 'you' : 'foe'; s.reason = reason + ' (more hoplites)'; return; }
  const hy = hpSum(s.units, 'you'), hf = hpSum(s.units, 'foe');
  if (hy !== hf) { s.winner = hy > hf ? 'you' : 'foe'; s.reason = reason + ' (more health)'; return; }
  s.winner = 'draw'; s.reason = reason + ' (level)';
}
const WINS = {
  annihilation: {
    label: 'Annihilation',
    after(s) { annihilationCheck(s); },
    atCap(s) { s.winner = 'draw'; s.reason = 'round limit'; }
  },
  rout: {
    label: 'Rout at half',
    after(s) {
      if (annihilationCheck(s)) return;
      const need = Math.ceil(s.cfg.N / 2);
      const ly = s.cfg.N - count(s.units, 'you'), lf = s.cfg.N - count(s.units, 'foe');
      if (ly >= need && lf >= need) { tiebreakByForces(s, 'both routed'); return; }
      if (lf >= need) { s.winner = 'you'; s.reason = 'rout'; }
      else if (ly >= need) { s.winner = 'foe'; s.reason = 'rout'; }
    },
    atCap(s) { tiebreakByForces(s, 'round limit'); }
  },
  breakthrough: {
    label: 'Breakthrough',
    after(s) {
      if (annihilationCheck(s)) return;
      const row = s.cfg.row;
      const y = s.units.some(u => u.team === 'you' && u.r === -row);
      const f = s.units.some(u => u.team === 'foe' && u.r === row);
      if (y && f) { s.winner = 'draw'; s.reason = 'both broke through'; }
      else if (y) { s.winner = 'you'; s.reason = 'breakthrough'; }
      else if (f) { s.winner = 'foe'; s.reason = 'breakthrough'; }
    },
    atCap(s) { s.winner = 'draw'; s.reason = 'round limit'; }
  },
  // The designer's proposal, read literally: whoever occupies the centre tile at the end of
  // each round (after the second player's turn) scores 1; first to 5; annihilation also wins.
  centerRound: {
    label: 'Centre, scored at round end',
    after(s) {
      if (annihilationCheck(s)) return;
      if (s.plies % 2 === 0) {                 // plies counted after this turn; even = round complete
        const o = occupant(s.units, CENTER);
        if (o) s.points[o]++;
      }
      centerWin(s, 5);
    },
    atCap(s) { pointsTiebreak(s); }
  },
  // Refinement: you score at the start of your own turn if you still hold the centre, i.e. only
  // after your hoplite has survived a full enemy turn and combat on it. Symmetric for both sides.
  centerHold: {
    label: 'Centre, scored after surviving an enemy turn',
    after(s) {
      if (annihilationCheck(s)) return;
      const mover = s.toMove;                  // the side about to move next
      if (occupant(s.units, CENTER) === mover) s.points[mover]++;
      centerWin(s, 5);
    },
    atCap(s) { pointsTiebreak(s); }
  },
  // Zone variant: the 7-tile centre; you score at the start of your turn if you have more
  // hoplites in the zone than the enemy.
  centerZone: {
    label: 'Centre zone of 7, majority after an enemy turn',
    after(s) {
      if (annihilationCheck(s)) return;
      const mover = s.toMove;
      let m = 0, o = 0;
      for (const t of ZONE) { const x = occupant(s.units, t); if (x === mover) m++; else if (x) o++; }
      if (m > o) s.points[mover]++;
      centerWin(s, 5);
    },
    atCap(s) { pointsTiebreak(s); }
  }
};
// Generic centre mode driven by cfg.center = { target, timing: 'round'|'hold'|'turn',
// contested, zone: 'tile'|'hex7'|'hex7only', komi, streak }.
function controls(s, team) {
  const c = s.cfg.center, U = s.units;
  if (c.zone === 'tile') {
    if (occupant(U, CENTER) !== team) return false;
    if (c.contested === 'majority') {
      // Contested only while enemies next to the centre match or outnumber your hoplites on and next to it.
      let mine = 0, theirs = 0;
      for (const u of U) { const d = hexDist(u, CENTER); if (d <= 1) { if (u.team === team) mine++; else theirs++; } }
      return mine > theirs;
    }
    if (c.contested && U.some(u => u.team !== team && hexDist(u, CENTER) === 1)) return false;
    return true;
  }
  let m = 0, o = 0;
  for (const t of ZONE) { const x = occupant(U, t); if (x === team) m++; else if (x) o++; }
  return c.zone === 'hex7only' ? (m > 0 && o === 0) : m > o;
}
function scoreMoment(s, team) {
  const c = s.cfg.center;
  if (c.lockUntil && Math.floor((s.plies - 1) / 2) + 1 < c.lockUntil) return;   // centre locked in the opening rounds
  if (controls(s, team)) {
    s.points[team]++;
    if (s.lastScorer && s.lastScorer !== team) s.flips = (s.flips || 0) + 1;
    s.lastScorer = team;
    if (s.firstScorePly == null) s.firstScorePly = s.plies;
  } else if (c.streak) {
    s.points[team] = 0;
  }
}
WINS.center = {
  label: 'Centre (configurable)',
  after(s) {
    if (annihilationCheck(s)) return;
    const c = s.cfg.center;
    if (c.rout) {
      // Rout path: a side that has lost at least half its hoplites loses.
      const need = Math.ceil(s.cfg.N / 2);
      const ly = s.cfg.N - count(s.units, 'you'), lf = s.cfg.N - count(s.units, 'foe');
      if (ly >= need && lf >= need) {
        if (s.points.you !== s.points.foe) { s.winner = s.points.you > s.points.foe ? 'you' : 'foe'; s.reason = 'both routed (more points)'; }
        else tiebreakByForces(s, 'both routed');
        return;
      }
      if (lf >= need) { s.winner = 'you'; s.reason = 'rout'; return; }
      if (ly >= need) { s.winner = 'foe'; s.reason = 'rout'; return; }
    }
    if (c.killPoints) {
      // One currency: every enemy hoplite killed is also worth a point.
      const lostY = s.cfg.N - count(s.units, 'you'), lostF = s.cfg.N - count(s.units, 'foe');
      const newF = lostY - (s.killsCounted ? s.killsCounted.foe : 0), newY = lostF - (s.killsCounted ? s.killsCounted.you : 0);
      s.points.you += newY; s.points.foe += newF;
      s.killsCounted = { you: lostF, foe: lostY };
    }
    if (c.timing === 'round') {
      if (s.plies % 2 === 0) {
        const holder = controls(s, 'you') ? 'you' : controls(s, 'foe') ? 'foe' : null;
        if (holder) scoreMoment(s, holder);
        if (c.streak) for (const t of ['you', 'foe']) if (t !== holder) s.points[t] = 0;
      }
    } else if (c.timing === 'hold') {
      scoreMoment(s, s.toMove);
    } else {
      for (const t of ['you', 'foe']) if (controls(s, t)) scoreMoment(s, t);
    }
    if (c.margin) marginWin(s, c.margin);         // tug of war: win by being `margin` points ahead
    else centerWin(s, c.target);
  },
  atCap(s) { pointsTiebreak(s); }
};
// Annihilation with a round limit, where the side with more hoplites (then more health) wins.
WINS.annihilationCap = {
  label: 'Annihilation, round limit with tiebreak',
  after(s) { annihilationCheck(s); },
  atCap(s) { tiebreakByForces(s, 'round limit'); }
};
// Annihilation with a shrinking battlefield: from round cfg.shrink.start, the safe radius drops by 1
// every cfg.shrink.every rounds (never below 1). At each round end, hoplites outside it lose 1 health.
function safeRadius(s) {
  const k = s.cfg.shrink, round = Math.floor(s.plies / 2);
  if (round < k.start) return s.cfg.Rb;
  return Math.max(1, s.cfg.Rb - 1 - Math.floor((round - k.start) / k.every));
}
WINS.annihilationShrink = {
  label: 'Annihilation, shrinking battlefield',
  after(s) {
    if (s.plies % 2 === 0) {
      const rad = safeRadius(s);
      if (rad < s.cfg.Rb) {
        for (const u of s.units) if (hexDist(u, CENTER) > rad) u.hp -= 1;
        s.units = s.units.filter(u => u.hp > 0);
      }
    }
    annihilationCheck(s);
  },
  atCap(s) { tiebreakByForces(s, 'round limit'); }
};
// Fair-timing shrink: when a player's turn begins, each of THEIR hoplites outside the safe area loses 1
// health, so both sides get the same chance to step back inside.
WINS.annihilationShrinkFair = {
  label: 'Annihilation, shrinking battlefield (per-player timing)',
  after(s) {
    const rad = safeRadius(s);
    if (rad < s.cfg.Rb) {
      for (const u of s.units) if (u.team === s.toMove && hexDist(u, CENTER) > rad) u.hp -= 1;
      s.units = s.units.filter(u => u.hp > 0);
    }
    annihilationCheck(s);
  },
  atCap(s) { tiebreakByForces(s, 'round limit'); }
};
function centerWin(s, target) {
  if (s.points.you >= target && s.points.foe >= target) { s.winner = 'draw'; s.reason = 'both reached points'; }
  else if (s.points.you >= target) { s.winner = 'you'; s.reason = 'centre points'; }
  else if (s.points.foe >= target) { s.winner = 'foe'; s.reason = 'centre points'; }
}
function marginWin(s, margin) {
  const d = s.points.you - s.points.foe;
  if (d >= margin) { s.winner = 'you'; s.reason = 'centre points'; }
  else if (-d >= margin) { s.winner = 'foe'; s.reason = 'centre points'; }
}
function pointsTiebreak(s) {
  if (s.points.you !== s.points.foe) { s.winner = s.points.you > s.points.foe ? 'you' : 'foe'; s.reason = 'round limit (more points)'; }
  else { s.winner = 'draw'; s.reason = 'round limit (level points)'; }
}

// ---------- computer player ----------
function links(units, team) {
  let n = 0;
  const at = new Map(units.map(u => [key(u.q, u.r), u]));
  for (const u of units) {
    if (u.team !== team) continue;
    const phi = C.FACING(u.f);
    for (const [dq, dr, a] of M.dirs) {
      if (C.rel(a, phi) !== 90) continue;
      const v = at.get(key(u.q + dq, u.r + dr));
      if (v && v.team === team && v.f === u.f) n++;
    }
  }
  return n;
}
// Weak sides (right, rear) that an enemy could step next to and strike next turn.
function exposure(units, team, Rb) {
  const at = new Map(units.map(u => [key(u.q, u.r), u]));
  const enemies = units.filter(u => u.team !== team);
  let n = 0;
  for (const u of units) {
    if (u.team !== team) continue;
    const phi = C.FACING(u.f);
    for (const [dq, dr, a] of M.dirs) {
      const d = C.rel(a, phi);
      if (!(d === 90 || Math.abs(d) === 150)) continue;
      const t = { q: u.q + dq, r: u.r + dr };
      if (!inside(Rb, t.q, t.r) || at.has(key(t.q, t.r))) continue;
      if (enemies.some(e => hexDist(e, t) === 1)) n++;
    }
  }
  return n;
}
function nearestEnemyAvg(units, team) {
  const mine = units.filter(u => u.team === team), theirs = units.filter(u => u.team !== team);
  if (!mine.length || !theirs.length) return 0;
  let s = 0;
  for (const u of mine) { let best = 99; for (const e of theirs) best = Math.min(best, hexDist(u, e)); s += best; }
  return s / mine.length;
}
function minDistTo(units, team, t) {
  let best = 99;
  for (const u of units) if (u.team === team) best = Math.min(best, hexDist(u, t));
  return best;
}
function evaluate(s, me) {
  const opp = other(me);
  if (s.winner) return s.winner === me ? 1e6 - s.plies : s.winner === 'draw' ? -50 : -1e6 + s.plies;
  const U = s.units, cfg = s.cfg;
  let v = 20 * (count(U, me) - count(U, opp)) + (hpSum(U, me) - hpSum(U, opp));
  v += 0.8 * (links(U, me) - links(U, opp));
  v -= 1.5 * (exposure(U, me, cfg.Rb) - exposure(U, opp, cfg.Rb));
  const w = cfg.win;
  if (w === 'centerRound' || w === 'centerHold' || w === 'centerZone') {
    v += 25 * (s.points[me] - s.points[opp]);
    if (w === 'centerZone') {
      let m = 0, o = 0;
      for (const t of ZONE) { const x = occupant(U, t); if (x === me) m++; else if (x) o++; }
      v += 3 * (m - o);
    } else {
      const oc = occupant(U, CENTER);
      if (oc === me) v += 8; else if (oc === opp) v -= 8;
    }
    v += 1.0 * (minDistTo(U, opp, CENTER) - minDistTo(U, me, CENTER));
  } else if (w === 'center') {
    const c = cfg.center;
    v += (c.streak ? 30 : 25) * (s.points[me] - s.points[opp]);
    if (c.zone === 'tile') {
      const oc = occupant(U, CENTER);
      if (oc === me) v += 8; else if (oc === opp) v -= 8;
      if (c.contested) {
        let am = 0, ao = 0;
        for (const u of U) if (hexDist(u, CENTER) === 1) { if (u.team === me) am++; else ao++; }
        v += 4 * (am - ao);
      }
    } else {
      let m = 0, o = 0;
      for (const t of ZONE) { const x = occupant(U, t); if (x === me) m++; else if (x) o++; }
      v += 3 * (m - o);
    }
    v += 1.0 * (minDistTo(U, opp, CENTER) - minDistTo(U, me, CENTER));
  } else if (w === 'breakthrough') {
    const goal = t => (t === 'you' ? -cfg.row : cfg.row);
    let dm = 99, dO = 99;
    for (const u of U) {
      if (u.team === me) dm = Math.min(dm, Math.abs(u.r - goal(me)));
      else dO = Math.min(dO, Math.abs(u.r - goal(opp)));
    }
    v += 4 * (dO - dm);
  }
  if (w === 'annihilationShrink' || w === 'annihilationShrinkFair') {
    // Look one round ahead: penalise hoplites that will be outside the safe area.
    const ahead = { cfg, plies: s.plies + 2 };
    const rad = safeRadius(ahead);
    for (const u of U) if (hexDist(u, CENTER) > rad) v += (u.team === me ? -6 : 6);
  }
  if (cfg.aggr) v -= cfg.aggr * nearestEnemyAvg(U, me);
  return v;
}
function chooseMove(s, R) {
  const me = s.toMove;
  const moves = legalMoves(s.units, me, s.cfg.Rb, s.cfg);
  if (!moves.length) return null;                 // no legal move: pass (simulation-only assumption)
  const scored = [];
  for (const mv of moves) {
    const t = afterTurn(s, mv);
    scored.push({ mv, v: evaluate(t, me), k: R() });   // k breaks exact ties at random, so neither side is favoured
  }
  scored.sort((a, b) => (b.v - a.v) || (a.k - b.k));
  const T = s.cfg.temp;
  if (!T) return scored[0].mv;
  const top = scored.slice(0, 8);
  const ws = top.map(x => Math.exp((x.v - top[0].v) / T));
  const sum = ws.reduce((a, b) => a + b, 0);
  let x = R() * sum;
  for (let i = 0; i < top.length; i++) { x -= ws[i]; if (x <= 0) return top[i].mv; }
  return top[0].mv;
}

// ---------- game loop ----------
function afterTurn(s, mv) {
  const r = applyTurn(s.units, mv, s.cfg);
  const t = { cfg: s.cfg, units: r.units, toMove: other(s.toMove), plies: s.plies + 1, points: { you: s.points.you, foe: s.points.foe }, winner: null, reason: null, lastDmg: r.dmg, lastTally: r.tally, flips: s.flips || 0, lastScorer: s.lastScorer || null, firstScorePly: s.firstScorePly == null ? null : s.firstScorePly, killsCounted: s.killsCounted ? { you: s.killsCounted.you, foe: s.killsCounted.foe } : null };
  WINS[s.cfg.win].after(t);
  return t;
}
function playGame(cfg, seed, first) {
  const R = rng(seed);
  const points = { you: 0, foe: 0 };
  if (cfg.center && cfg.center.komi) points[other(first)] = cfg.center.komi;   // head start for the second player
  let s = { cfg, units: setup(cfg), toMove: first, plies: 0, points, winner: null, reason: null, flips: 0, lastScorer: null, firstScorePly: null };
  const log = { firstDamagePly: null, zeroDamagePliesAfterContact: 0, pliesAfterContact: 0, moves: [] };
  const cap = cfg.maxRounds * 2;
  const frames = cfg.record ? [] : null;
  const pack = us => us.map(u => [u.id, u.q, u.r, u.f, u.hp]);
  while (!s.winner && s.plies < cap) {
    const mv = chooseMove(s, R);
    if (cfg.keepMoves) log.moves.push(mv ? s.toMove + ':' + mv.id + '@' + mv.q + ',' + mv.r + '/' + mv.f : s.toMove + ':pass');
    if (frames) {
      // Re-run this turn step by step to capture the phases for a replay.
      const moved = s.units.map(u => (mv && u.id === mv.id ? Object.assign({}, u, { q: mv.q, r: mv.r, f: mv.f }) : Object.assign({}, u)));
      const strikes = C.combat(moved.map(u => Object.assign({}, u)), cfg.variant, cfg.st, 'best').map(x => [x.att.id, x.def.id, x.dmg]);
      frames.push({ m: s.toMove, mv: mv ? [mv.id, mv.q, mv.r, mv.f] : null, pre: pack(s.units), moved: pack(moved), strikes });
    }
    s = afterTurn(s, mv);
    if (frames) {
      const fr = frames[frames.length - 1];
      fr.post = pack(s.units);
      fr.pts = [s.points.you, s.points.foe];
      if (cfg.win === 'annihilationShrink' || cfg.win === 'annihilationShrinkFair') {
        fr.safe = safeRadius({ cfg, plies: s.plies });
        // Damage from standing outside the safe area = health lost beyond what the strikes explain.
        const expected = new Map(fr.moved.map(u => [u[0], u[4]]));
        for (const [, d, dmg] of fr.strikes) expected.set(d, expected.get(d) - dmg);
        fr.zone = [];
        for (const [id, hp] of expected) {
          if (hp <= 0) continue;
          const p = fr.post.find(x => x[0] === id);
          const now = p ? p[4] : 0;
          if (now < hp) fr.zone.push([id, hp - now]);
        }
      }
      if (s.winner) fr.end = [s.winner, s.reason];
    }
    if (s.lastDmg > 0 && log.firstDamagePly === null) log.firstDamagePly = s.plies;
    if (log.firstDamagePly !== null) { log.pliesAfterContact++; if (s.lastDmg === 0) log.zeroDamagePliesAfterContact++; }
    // Engagement tallies
    log.T = log.T || { n: 0, front: 0, side: 0, rear: 0, wall: 0, ganged: 0, gangSaved: 0 };
    if (s.lastTally) for (const k in log.T) log.T[k] += s.lastTally[k];
    const scoredNow = (s.points.you + s.points.foe) !== (log.prevPts == null ? 0 : log.prevPts);
    if (log.firstScorer == null && scoredNow) log.firstScorer = s.points.you > (log.prevYou || 0) ? 'you' : 'foe';
    if (log.firstDamagePly !== null) { log.after = (log.after || 0) + 1; if (s.lastDmg === 0 && !scoredNow) log.dead = (log.dead || 0) + 1; }
    // Longest run of turns with no damage and no point: over the whole game, and from the first damage on.
    const quietNow = s.lastDmg === 0 && !scoredNow;
    log.quietAll = quietNow ? (log.quietAll || 0) + 1 : 0;
    log.longestQuietAll = Math.max(log.longestQuietAll || 0, log.quietAll);
    if (log.firstDamagePly !== null) {
      log.quiet = quietNow ? (log.quiet || 0) + 1 : 0;
      log.longestQuiet = Math.max(log.longestQuiet || 0, log.quiet);
    }
    log.prevPts = s.points.you + s.points.foe;
    log.prevYou = s.points.you;
    // Biggest points lead each side ever held (for comeback measures).
    const lead = s.points.you - s.points.foe;
    log.maxLeadYou = Math.max(log.maxLeadYou || 0, lead);
    log.maxLeadFoe = Math.max(log.maxLeadFoe || 0, -lead);
    // How many hoplites stand in the 7-tile centre zone (both sides), measured after every turn.
    let inZone = 0;
    for (const u of s.units) if (hexDist(u, CENTER) <= 1) inZone++;
    log.zoneSum = (log.zoneSum || 0) + inZone;
    sanity(s);
  }
  if (!s.winner) {
    WINS[cfg.win].atCap(s);
    if (frames && frames.length) frames[frames.length - 1].end = [s.winner, s.reason];
  }
  return {
    frames,
    winner: s.winner, reason: s.reason, plies: s.plies, first,
    flips: s.flips || 0, firstScorePly: s.firstScorePly,
    zonePerSide: s.plies ? (log.zoneSum || 0) / s.plies / 2 : 0,
    T: log.T || null, firstScorer: log.firstScorer || null, deadShare: log.after ? (log.dead || 0) / log.after : null,
    longestQuiet: log.longestQuiet || 0, longestQuietAll: log.longestQuietAll || 0,
    maxLead: { you: log.maxLeadYou || 0, foe: log.maxLeadFoe || 0 },
    kills: 2 * cfg.N - s.units.length,
    firstDamagePly: log.firstDamagePly,
    stallShare: log.pliesAfterContact ? log.zeroDamagePliesAfterContact / log.pliesAfterContact : null,
    left: { you: count(s.units, 'you'), foe: count(s.units, 'foe') },
    points: s.points, moves: log.moves
  };
}
function sanity(s) {
  const seen = new Set();
  for (const u of s.units) {
    const k = key(u.q, u.r);
    if (seen.has(k)) throw new Error('two hoplites on ' + k);
    seen.add(k);
    if (!inside(s.cfg.Rb, u.q, u.r)) throw new Error('off board ' + k);
    if (u.hp <= 0) throw new Error('dead hoplite left on board');
    if (u.f < 0 || u.f > 5) throw new Error('bad facing');
  }
}

globalThis.Sim = { setup, legalMoves, applyTurn, WINS, playGame, evaluate, rng, count };

