<script setup lang="ts">
// Game over (spec 9.2): the winner and the reason in words, then Rematch, Home and Copy game record. The
// board stays behind it, and closing it leaves the game on screen to look back over.
import { onMounted, useTemplateRef } from 'vue';

import RecordCopy from './RecordCopy.vue';

defineProps<{ words: string; headline?: string | null; record: () => Promise<string> }>();
const emit = defineEmits<{ rematch: []; home: []; close: [] }>();

// The result takes the focus as it opens, so the keyboard starts from it rather than behind it.
const panel = useTemplateRef<HTMLElement>('panel');
onMounted(() => panel.value?.focus());
</script>

<template>
  <section
    ref="panel"
    class="verdict over"
    role="dialog"
    aria-modal="true"
    aria-labelledby="over-words"
    tabindex="-1"
  >
    <p class="eyebrow">Game over</p>
    <h2 id="over-words">
      <span v-if="headline">{{ headline }} </span>{{ words }}
    </h2>
    <div class="buttons">
      <button type="button" class="btn primary" @click="emit('rematch')">Rematch</button>
      <button type="button" class="btn" @click="emit('home')">Home</button>
      <button type="button" class="btn" @click="emit('close')">Look over the game</button>
    </div>
    <RecordCopy :record="record" />
  </section>
</template>
