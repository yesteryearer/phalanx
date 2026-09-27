// The walk-through page's data (design-achilles 2.4): the trips the walkthrough program writes, compacted
// for spec/explorations/achilles-walkthrough.html and written into it in place of its `const DATA = …;`
// line. Each step keeps its eight strongest options in the order the search ranks them (the higher score,
// then the stronger hunch, then the first in the list), so the option the trip took comes first; the
// script stops if it does not. Each trip also gets its story in words. From the repository's root:
//   cargo run --release -p phalanx-ai --bin walkthrough -- --trips 12 > q39.json
//   cargo run --release -p phalanx-ai --bin walkthrough -- --trips 12 --position "<the start>" > start.json
//   node spec/explorations/achilles-data/build.js q39.json start.json spec/explorations/achilles-walkthrough.html
'use strict';
const fs = require('fs');

const KEEP = 8;
// The walkthrough's three runs, in its order.
const RUNS = [
  ['alphazero', 'Achilles v0.0'],
  ['katago', "Achilles v0.0, KataGo's rule"],
  ['diogenes', 'Diogenes v0.1'],
];
// Both searches keep a table of every pair of picks up to this many pairs (Settings::table_limit).
const TABLE_LIMIT = 64;

// Numbers as the page writes them: three decimals and a true minus sign.
const MINUS = '−';
const fixed = (x) => Math.abs(x).toFixed(3);
const num = (x) => (x < 0 && fixed(x) !== '0.000' ? MINUS : '') + fixed(x);
const signed = (x) => (fixed(x) === '0.000' ? '0.000' : (x > 0 ? '+' : MINUS) + fixed(x));
const share = (p) => (p > 0 && p < 0.0005 ? '<0.001' : p.toFixed(3));
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const bold = (s) => `<b>${esc(s)}</b>`;
const times = (n) => (n === 1 ? 'once' : n === 2 ? 'twice' : `${n} times`);
const round = (x) => (x === null ? null : Math.round(x * 1e6) / 1e6);

// The search's own order where one side chooses: an untried option under Diogenes' rule scores +∞.
const score = (o) => (o.score === null ? Infinity : o.score);
const rank = (a, b) => score(b) - score(a) || b.prior - a.prior || a.option - b.option;
const ranked = (step) => step.options.map((o, option) => ({ option, ...o })).sort(rank);
const chooses = (decides) => / (moves|picks targets)$/.test(decides);
const blind = (decides) => decides.startsWith('both');

function compactStep(step) {
  const order = ranked(step);
  const [took] = step.takenOption;
  if (chooses(step.decides) && order.length && (order[0].option !== took || step.next !== took)) {
    throw new Error(`${step.ppn}: the trip took option ${took}, but the search ranks ${order[0].option} first`);
  }
  const untried = step.options.find((o) => o.value === null && o.score !== null);
  const out = {
    ppn: step.ppn,
    decides: step.decides,
    taken: step.taken,
    option: step.takenOption,
    new: step.new,
    count: step.options.length,
    standIn: untried ? round(untried.score - untried.bonus) : null,
    rows: order
      .slice(0, KEEP)
      .map((o) => [o.option, o.name, round(o.prior), o.visits, round(o.value), round(o.bonus), round(o.score)]),
  };
  if (step.mixes) {
    const mix = (m) => ({ current: m.current.map(round), average: m.average.map(round) });
    out.mixes = { athens: mix(step.mixes.athens), sparta: mix(step.mixes.sparta) };
  }
  return out;
}

// What the trip does at the root, in words.
function rootWords(run, first, k, total) {
  const [top, next] = ranked(first);
  if (run === 'diogenes') {
    if (!top) {
      return `His first trip lists the ${total} moves here and takes the first, ${bold(first.taken)}. Every move gets one trip, in order, before any gets a second.`;
    }
    if (top.value === null) {
      return `He has tried ${k - 1} of the ${total} moves here, so he takes the next in the list, ${bold(top.name)}.`;
    }
    return `Every move here has had its trip, so he takes the best score, ${bold(top.name)}: worth ${signed(top.value)}, with a bonus of ${num(top.bonus)}, ${num(top.score)} in all.`;
  }
  if (k === 1) {
    const start = `Nothing has been tried yet, so √N is 0, every bonus is 0, and every move scores ${num(top.score)}.`;
    return next && next.prior === top.prior
      ? `${start} The tie goes to the strongest hunch, ${share(top.prior)}, but several moves share it, so it goes to the first of them in the list, ${bold(top.name)}.`
      : `${start} The tie goes to the move with the strongest hunch, ${bold(top.name)}, at ${share(top.prior)}.`;
  }
  const standIn = top.score - top.bonus;
  let words =
    top.value === null
      ? `${bold(top.name)} gets its first trip. Untried, it counts as ${standIn === 0 ? '0' : signed(standIn)}, and its hunch of ${share(top.prior)} gives it a bonus of ${num(top.bonus)}, for a score of ${num(top.score)}.`
      : `${bold(top.name)} again. Tried ${times(top.visits)}, it is worth ${signed(top.value)}, and its bonus is ${num(top.bonus)}, for a score of ${num(top.score)}.`;
  if (next && next.score === top.score) {
    words +=
      next.prior === top.prior
        ? ` ${esc(next.name)} ties with it on score and hunch, and the first in the list goes first.`
        : ` ${esc(next.name)} ties with it on score, and the stronger hunch goes first.`;
  } else if (next) {
    words += ` The next best, ${esc(next.name)}, scores ${num(next.score)}.`;
  }
  return words;
}

// A step below the root, in words.
function stepWords(step) {
  const who = step.decides.split(' ')[0];
  if (blind(step.decides)) {
    const [n0, n1] = [step.mixes.athens.current.length, step.mixes.sparta.current.length];
    const [t0, t1] = step.takenOption;
    const which =
      step.new && n0 * n1 <= TABLE_LIMIT ? `pair ${t0 * n1 + t1 + 1} of ${n0 * n1}` : 'drawn from their mixes';
    return `both sides pick blind, ${bold(step.taken)}, ${which}`;
  }
  return `${who} ${step.decides.endsWith('picks targets') ? 'picks' : 'moves'} ${bold(step.taken)}`;
}

// Where the trip ends, and what it carries back up.
function endWords(trip, k) {
  const { end, backup } = trip;
  const judged = backup[backup.length - 1].value[1];
  const over = /^the game is over, (\S+) to Athens$/.exec(end.decides);
  let words;
  if (over) {
    const payoff = Number(over[1]);
    const result = payoff > 0 ? 'won by Athens' : payoff < 0 ? 'won by Sparta' : 'drawn';
    words = `The trip reaches the end of the game, ${result}, worth ${signed(payoff)} for Athens.`;
  } else {
    const where = end.decides.replace('both sides pick targets, blind', 'both sides pick targets blind');
    words = end.created
      ? `The trip ends at a new position, where ${where}, and judges it ${signed(judged)} for Athens.`
      : `The trip ends at a position already in the tree, where ${where}, worth ${signed(judged)} for Athens.`;
  }
  const [was, now] = backup[0].value;
  if (k === 1) return `${words} The root's value is now ${signed(now)}.`;
  return signed(was) === signed(now)
    ? `${words} Carried back up, it leaves the root's value at ${signed(now)}.`
    : `${words} Carried back up, it moves the root's value from ${signed(was)} to ${signed(now)}.`;
}

function compactRun(run, key, total) {
  return run.trips.map((trip, i) => {
    const k = i + 1;
    const first = trip.steps[0];
    const root = trip.backup[0];
    const before = first.options.reduce((sum, o) => sum + o.visits, 0);
    if (root.visits[0] !== k - 1 || root.visits[1] !== k || (first.options.length && before !== k - 1)) {
      throw new Error(`${run.name}, trip ${k}: the root's visits do not add up`);
    }
    // The root's moves tried so far, this trip included.
    const tried = {};
    for (const o of first.options) if (o.visits > 0) tried[o.name] = o.visits;
    tried[first.taken] = (tried[first.taken] || 0) + 1;
    const deeper = trip.steps.slice(1);
    const story = [
      rootWords(key, first, k, total),
      ...(deeper.length ? [`Below it, ${deeper.map(stepWords).join(', then ')}.`] : []),
      endWords(trip, k),
    ].join(' ');
    return {
      steps: trip.steps.map(compactStep),
      end: {
        ppn: trip.end.ppn,
        decides: trip.end.decides,
        created: trip.end.created,
        priors: trip.end.priors.map(([name, p]) => [name, round(p)]),
      },
      backup: trip.backup.map((c) => [c.visits[0], c.visits[1], round(c.value[0]), round(c.value[1])]),
      tried,
      story,
    };
  });
}

function compact(trace) {
  // The root's options: every trip's first step lists them, except a first trip that expands the root.
  const total = Math.max(...trace.runs.flatMap((run) => run.trips.map((t) => t.steps[0].options.length)));
  const runs = {};
  RUNS.forEach(([key, name], i) => {
    if (trace.runs[i].name !== name) throw new Error(`run ${i} is ${trace.runs[i].name}, not ${name}`);
    runs[key] = compactRun(trace.runs[i], key, total);
  });
  return { position: trace.position, trips: trace.trips, seed: trace.seed, options: total, runs };
}

const [q39, start, page] = process.argv.slice(2);
if (!page) {
  console.error('usage: node build.js <worked-example.json> <start.json> <page.html>');
  process.exit(2);
}
const read = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));
const data = { q39: compact(read(q39)), start: compact(read(start)) };
const line = `const DATA = ${JSON.stringify(data).replace(/<\//g, '<\\/')};`;
const html = fs.readFileSync(page, 'utf8');
if (!/^const DATA = .*;$/m.test(html)) throw new Error(`${page} has no \`const DATA = …;\` line`);
fs.writeFileSync(page, html.replace(/^const DATA = .*;$/m, () => line));
for (const [key, pos] of Object.entries(data)) {
  for (const [run, trips] of Object.entries(pos.runs)) {
    trips.forEach((trip, i) => console.log(`${key} ${run} ${i + 1}: ${trip.story}`));
  }
}
console.error(`wrote ${line.length} bytes of data into ${page}`);
