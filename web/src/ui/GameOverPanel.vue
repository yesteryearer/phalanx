<script setup lang="ts">
// Game over (spec 9.2): the winner and the reason in words, then Rematch, Home and Copy game record. The
// board stays behind it, and closing it leaves the game on screen to look back over.
import RecordCopy from './RecordCopy.vue';

defineProps<{ words: string; record: () => Promise<string> }>();
const emit = defineEmits<{ rematch: []; home: []; close: [] }>();
</script>

<template>
  <section class="verdict over" role="dialog" aria-labelledby="over-words">
    <p class="eyebrow">Game over</p>
    <h2 id="over-words">{{ words }}</h2>
    <div class="buttons">
      <button type="button" class="btn primary" @click="emit('rematch')">Rematch</button>
      <button type="button" class="btn" @click="emit('home')">Home</button>
      <button type="button" class="btn" @click="emit('close')">Look over the game</button>
    </div>
    <RecordCopy :record="record" />
  </section>
</template>
