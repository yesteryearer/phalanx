<script setup lang="ts">
// Home (spec 9.2): a game against Diogenes, or a local test game. Settings arrive with milestone 3.
const emit = defineEmits<{ computer: []; local: [] }>();
</script>

<template>
  <main class="wrap home">
    <header>
      <p class="eyebrow">Hoplites on a field of hexes</p>
      <h1>Phalanx</h1>
      <p class="lead">
        Each turn one hoplite moves, then every hoplite with an enemy in front strikes at once. Hold
        the centre long enough to score five points, or leave the enemy no hoplite standing.
      </p>
    </header>
    <div class="buttons">
      <button type="button" class="btn primary" @click="emit('computer')">
        Play against Diogenes
      </button>
      <button type="button" class="btn" @click="emit('local')">Local test game</button>
    </div>
  </main>
</template>
