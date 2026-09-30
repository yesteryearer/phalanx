<script setup lang="ts">
// New game against Diogenes (spec 9.2): the side the human plays, and how hard Diogenes searches. The
// clock arrives with the clocks (spec 8); these games are untimed.
import { computed, ref } from 'vue';

import type { SideChoice } from '../game/useGame';

const emit = defineEmits<{
  start: [choice: { side: SideChoice; simulations: number }];
  home: [];
}>();

const SIDES = [
  { value: 'A', label: 'Athens' },
  { value: 'S', label: 'Sparta' },
  { value: 'random', label: 'Random' },
] as const;
// Each strength's note says what was measured: its move time in WebAssembly, and the arena's results.
const STRENGTHS = [
  {
    value: 3_000,
    label: '3,000',
    note: 'Quick, and it falls for an opening trap when it plays Athens.',
  },
  {
    value: 10_000,
    label: '10,000',
    note: 'It won all 200 of its test games against the one-move player.',
  },
  { value: 30_000, label: '30,000', note: 'Deeper, at about a tenth of a second a move.' },
  {
    value: 100_000,
    label: '100,000',
    note: 'The deepest, at under half a second a move and up to a second in a fight.',
  },
] as const;

const side = ref<SideChoice>('A');
const simulations = ref<number>(10_000);
const note = computed(() => STRENGTHS.find((s) => s.value === simulations.value)?.note ?? '');
</script>

<template>
  <main class="wrap home newgame">
    <header>
      <p class="eyebrow">New game</p>
      <h1>Against Diogenes</h1>
      <p class="lead">
        Diogenes v0.2 searches ahead before every move and every choice of targets. Pick your side
        and how many positions it looks at each time. The game is untimed.
      </p>
    </header>
    <fieldset class="choice">
      <legend>Your side</legend>
      <div class="seg">
        <template v-for="s in SIDES" :key="s.value">
          <input :id="`side-${s.value}`" v-model="side" type="radio" name="side" :value="s.value" />
          <label :for="`side-${s.value}`">{{ s.label }}</label>
        </template>
      </div>
      <p class="hint">Athens moves first.</p>
    </fieldset>
    <fieldset class="choice">
      <legend>Diogenes’ strength, in simulations a move</legend>
      <div class="seg">
        <template v-for="s in STRENGTHS" :key="s.value">
          <input
            :id="`strength-${s.value}`"
            v-model="simulations"
            type="radio"
            name="strength"
            :value="s.value"
          />
          <label :for="`strength-${s.value}`">{{ s.label }}</label>
        </template>
      </div>
      <p class="hint">{{ note }}</p>
    </fieldset>
    <div class="buttons">
      <button type="button" class="btn primary" @click="emit('start', { side, simulations })">
        Start
      </button>
      <button type="button" class="btn" @click="emit('home')">Home</button>
    </div>
  </main>
</template>
