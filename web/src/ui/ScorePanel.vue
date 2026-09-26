<script setup lang="ts">
// Each side's centre points toward the win, as pips, and its hoplites left (spec 9.3).
import { sideName } from '../game/format';
import type { Side } from '../protocol/types';

defineProps<{
  points: readonly [number, number];
  pieces: readonly [number, number];
  toWin: number;
}>();

const SIDES: readonly Side[] = ['A', 'S'];
</script>

<template>
  <dl class="score">
    <div
      v-for="(side, i) in SIDES"
      :key="side"
      :class="['score-side', side === 'A' ? 'athens' : 'sparta']"
    >
      <dt>{{ sideName(side) }}</dt>
      <dd class="pips" :aria-label="`${points[i]} of ${toWin} centre points`">
        <span v-for="k in toWin" :key="k" :class="['pip', { on: k <= (points[i] ?? 0) }]" />
      </dd>
      <dd class="left">{{ pieces[i] }} {{ pieces[i] === 1 ? 'hoplite' : 'hoplites' }}</dd>
    </div>
  </dl>
</template>
