<script setup lang="ts">
// The app (design-m2-m3 section 4.1): Home, or the game, switched by one ref with no router. A `?ppn=`
// address starts a local test game from that position at once (spec 9.2), and `?perf=1` puts each call to
// the authority on the performance timeline as `authority:<type>`, for `npm run perf` (spec 11.5).
import { ref } from 'vue';

import { type Timer, connect } from './authority/client';
import { isoDate } from './game/format';
import { useGame } from './game/useGame';
import GameScreen from './screens/GameScreen.vue';
import HomeScreen from './screens/HomeScreen.vue';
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
});

const position = address.get('ppn') ?? undefined;
const screen = ref<'home' | 'game'>('home');

function play(): void {
  screen.value = 'game';
  void game.start(position);
}
if (position !== undefined) play();
</script>

<template>
  <HomeScreen v-if="screen === 'home'" @local="play" />
  <GameScreen v-else :game="game" @rematch="play" @home="screen = 'home'" />
</template>
