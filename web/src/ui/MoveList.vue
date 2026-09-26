<script setup lang="ts">
// The moves of the game as a tree (spec 9.3): the game's own line, with each variation indented after the
// move it replaces, as a chess analysis board shows them. Choosing a move puts its position on the board.
// `current` is the position on the board, or null for a turn whose targets are still being chosen.
import type { Row } from '../game/tree';

defineProps<{ rows: readonly Row[]; current: number | null; pending: string | null }>();
const emit = defineEmits<{ select: [node: number] }>();
</script>

<template>
  <section class="moves" aria-label="Moves">
    <p class="h-small">Moves</p>
    <ol v-if="rows.length || pending" class="move-list">
      <li class="move start">
        <button
          type="button"
          :class="{ current: current === 0 }"
          :aria-current="current === 0 ? 'step' : undefined"
          @click="emit('select', 0)"
        >
          Start
        </button>
      </li>
      <li
        v-for="row in rows"
        :key="row.node"
        :class="['move', row.main ? 'main' : 'variation']"
        :style="{ '--depth': row.depth }"
      >
        <button
          type="button"
          :class="{ current: row.node === current }"
          :aria-current="row.node === current ? 'step' : undefined"
          @click="emit('select', row.node)"
        >
          {{ row.line }}
        </button>
      </li>
      <li
        v-if="pending"
        :class="['move', 'pending', { current: current === null }]"
        :aria-current="current === null ? 'step' : undefined"
      >
        {{ pending }}
      </li>
    </ol>
    <p v-else class="empty">No moves yet.</p>
  </section>
</template>
