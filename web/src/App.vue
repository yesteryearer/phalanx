<script setup lang="ts">
// The app (design-m2-m3 section 4.1): Home, New game or the game, switched by one ref with no router. A
// `?ppn=` address starts a local test game from that position at once (spec 9.2), `?seed=` fixes
// Diogenes' seed for tests, and `?perf=1` puts each call to the authority on the performance timeline as
// `authority:<type>`, for `npm run perf` (spec 11.5).
import { ref } from 'vue';

import { type Timer, connect } from './authority/client';
import { isoDate } from './game/format';
import { type SideChoice, useGame } from './game/useGame';
import type { Side } from './protocol/types';
import GameScreen from './screens/GameScreen.vue';
import HomeScreen from './screens/HomeScreen.vue';
import NewGameScreen from './screens/NewGameScreen.vue';
import { loadSettings } from './settings/settings';
import { safeStore } from './settings/storage';

const settings = loadSettings(safeStore(() => localStorage));
// The board's CSS animations run at the same speed as the presentation (spec 9.6).
document.documentElement.style.setProperty(
  '--anim',
  String({ normal: 1, fast: 0.5, off: 0 }[settings.speed]),
);
const motion = matchMedia('(prefers-reduced-motion: reduce)');
const address = new URLSearchParams(location.search);
const timer: Timer | undefined =
  address.get('perf') === '1'
    ? {
        now: () => performance.now(),
        measure: (name, start, end) => {
          performance.measure(name, { start, end });
        },
      }
    : undefined;

/** Diogenes' seed: `?seed=` when the address gives a whole number, otherwise 53 random bits. */
const fixed = Number(address.get('seed') ?? Number.NaN);
function seed(): number {
  if (Number.isSafeInteger(fixed) && fixed >= 0) return fixed;
  const [high = 0, low = 0] = crypto.getRandomValues(new Uint32Array(2));
  return (high & 0x1f_ffff) * 2 ** 32 + low;
}

const game = useGame({
  connect: (onEvent, onFailure) => {
    const worker = new Worker(new URL('./authority/worker.ts', import.meta.url), {
      type: 'module',
    });
    return connect(worker, onEvent, onFailure, timer);
  },
  clock: {
    now: () => performance.now(),
    frame: (run) => {
      requestAnimationFrame(() => {
        run();
      });
    },
  },
  settings: () => settings,
  reduced: () => motion.matches,
  today: () => isoDate(new Date()),
  seed,
});

const position = address.get('ppn') ?? undefined;
const screen = ref<'home' | 'new' | 'game'>('home');
/** The last choice made on the New game screen, for Rematch; null after a local test game. */
let choice: { side: SideChoice; simulations: number } | null = null;

function play(): void {
  choice = null;
  screen.value = 'game';
  void game.start(position);
}

/** Starts a game against Diogenes. Random picks the side afresh each time, as Rematch does too. */
function playComputer(chosen: { side: SideChoice; simulations: number }): void {
  choice = chosen;
  const [bits = 0] = crypto.getRandomValues(new Uint8Array(1));
  const side: Side = chosen.side === 'random' ? (bits & 1 ? 'S' : 'A') : chosen.side;
  screen.value = 'game';
  void game.startComputer(side, chosen.simulations);
}

function rematch(): void {
  if (choice) playComputer(choice);
  else play();
}
if (position !== undefined) play();
</script>

<template>
  <HomeScreen v-if="screen === 'home'" @computer="screen = 'new'" @local="play" />
  <NewGameScreen v-else-if="screen === 'new'" @start="playComputer" @home="screen = 'home'" />
  <GameScreen v-else :game="game" @rematch="rematch" @home="screen = 'home'" />
</template>
