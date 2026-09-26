<script setup lang="ts">
// The moves of the game in notation (spec 9.3).
defineProps<{ moves: readonly string[] }>();
</script>

<template>
  <section class="moves" aria-label="Moves">
    <p class="h-small">Moves</p>
    <ol v-if="moves.length" class="move-list">
      <li v-for="(move, i) in moves" :key="i">{{ move }}</li>
    </ol>
    <p v-else class="empty">No moves yet.</p>
  </section>
</template>
