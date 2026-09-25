// Pick representative games from experiment3's per-game list and re-run them with recording.
// Games are deterministic given (config, seed, first mover), so the replays are the exact games counted.
load('sim.js');
const text = readFile('experiment3-out.txt');
const games = JSON.parse(text.split('\n').find(l => l.startsWith('GAMES ')).slice(6));
const boards = { small: { Rb: 4, N: 6, row: 3 }, large: { Rb: 5, N: 7, row: 4 } };
const modes = {
  E1_annihilation:        { win: 'annihilation', maxRounds: 60 },
  E3_annihilation_shrink: { win: 'annihilationShrink', maxRounds: 60, shrink: { start: 12, every: 3 } },
  E4_centre_as_proposed:  { win: 'center', maxRounds: 60, center: { target: 5, timing: 'round', contested: false, zone: 'tile' } },
  E5_centre_contested:    { win: 'center', maxRounds: 60, center: { target: 5, timing: 'round', contested: true, zone: 'tile' } },
  E6_centre_contested_hold: { win: 'center', maxRounds: 60, center: { target: 5, timing: 'hold', contested: true, zone: 'tile' } },
  E7_breakthrough:        { win: 'breakthrough', maxRounds: 60 }
};
const profiles = { cautious: 0, aggressive: 0.6 };
function pick(filter, score) {
  const c = games.filter(filter);
  if (!c.length) return null;
  c.sort((a, b) => score(b) - score(a) || a.seed - b.seed);
  return c[0];
}
const picks = [
  { key: 'race', title: 'Central Control as proposed: the race', mode: 'E4_centre_as_proposed',
    g: pick(x => x.mode === 'E4_centre_as_proposed' && x.board === 'small' && x.profile === 'aggressive' && x.kills === 0 && x.winner === x.first, x => -Math.abs(x.plies - 16)) },
  { key: 'hill', title: 'Central Control, refined: the fight for the hill', mode: 'E6_centre_contested_hold',
    g: pick(x => x.mode === 'E6_centre_contested_hold' && x.board === 'small' && x.profile === 'aggressive' && x.reason === 'centre points' && x.flips >= 1, x => x.kills * 10 + (Math.min(x.pts.you, x.pts.foe)) * 8 - Math.abs(x.plies - 60)) },
  { key: 'hillwipe', title: 'Central Control, refined: won by wiping out the enemy', mode: 'E6_centre_contested_hold',
    g: pick(x => x.mode === 'E6_centre_contested_hold' && x.board === 'small' && x.profile === 'aggressive' && x.reason === 'annihilation', x => (x.pts.you + x.pts.foe) * 5 - Math.abs(x.plies - 60)) },
  { key: 'stall', title: 'Annihilation: the stall', mode: 'E1_annihilation',
    g: pick(x => x.mode === 'E1_annihilation' && x.board === 'small' && x.profile === 'aggressive' && x.winner === 'draw', x => x.kills) },
  { key: 'shrink', title: 'Annihilation with a shrinking battlefield', mode: 'E3_annihilation_shrink',
    g: pick(x => x.mode === 'E3_annihilation_shrink' && x.board === 'small' && x.profile === 'aggressive' && x.reason === 'annihilation', x => x.kills - Math.abs(x.plies - 70) / 10) },
  { key: 'runner', title: 'Breakthrough: the runner', mode: 'E7_breakthrough',
    g: pick(x => x.mode === 'E7_breakthrough' && x.board === 'small' && x.profile === 'aggressive' && x.reason === 'breakthrough', x => -x.kills * 10 - x.plies) }
];
const out = [];
for (const p of picks) {
  if (!p.g) { print('no game for ' + p.key); continue; }
  const g = p.g;
  const cfg = Object.assign({ st: { A: 3, R: 2, H: 6 }, variant: 'atk', temp: 1.5, aggr: profiles[g.profile], record: true }, boards[g.board], modes[p.mode]);
  const res = Sim.playGame(cfg, g.seed, g.first);
  if (res.winner !== g.winner || res.plies !== g.plies) throw new Error('replay mismatch for ' + p.key);
  const frames = res.frames.map(f => ({ m: f.m, mv: f.mv, moved: f.moved, strikes: f.strikes, post: f.post, pts: f.pts, safe: f.safe, zone: f.zone, end: f.end }));
  out.push({ key: p.key, title: p.title, mode: p.mode, board: g.board, profile: g.profile, seed: g.seed, first: g.first,
    Rb: cfg.Rb, N: cfg.N, row: cfg.row, win: cfg.win, center: cfg.center || null, shrink: cfg.shrink || null,
    winner: res.winner, reason: res.reason, plies: res.plies, kills: res.kills, flips: res.flips,
    setup: Sim.setup(cfg).map(u => [u.id, u.q, u.r, u.f, u.hp]), frames });
  print(`${p.key}: seed ${g.seed} first ${g.first} -> ${res.winner} (${res.reason}) in ${res.plies / 2} rounds, kills ${res.kills}, flips ${res.flips}, pts ${res.points.you}-${res.points.foe}`);
}
print('REPLAYS ' + JSON.stringify(out));
