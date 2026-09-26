<script setup lang="ts">
// The phase bar (spec 9.1), in the style of MTG Arena: where the turn stands, and what it skipped.
import { PHASES, type Phase } from '../game/phases';

defineProps<{ classes: readonly string[] }>();

const LABELS: Record<Phase, string> = {
  move: 'Move',
  assign: 'Assign attacks',
  reveal: 'Reveal',
  damage: 'Damage',
  fallen: 'Fallen',
  next: 'Next turn',
};
</script>

<template>
  <div class="phase-bar" aria-label="Turn phases">
    <div v-for="(phase, i) in PHASES" :key="phase" :class="['ph', classes[i]]" :data-ph="phase">
      {{ LABELS[phase] }}
    </div>
  </div>
</template>
