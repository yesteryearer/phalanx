<script setup lang="ts">
// Copy game record (spec 9.7): the record goes to the clipboard, or, where there is none, into a text box
// selected for copying by hand.
import { nextTick, ref, useTemplateRef } from 'vue';

const props = defineProps<{ record: () => Promise<string> }>();

const copied = ref(false);
const fallback = ref<string | null>(null);
const box = useTemplateRef<HTMLTextAreaElement>('box');

async function copy(): Promise<void> {
  const text = await props.record();
  // The clipboard is missing outside a secure context, and writing to it can be refused.
  const clipboard = navigator.clipboard as Clipboard | undefined;
  try {
    if (!clipboard) throw new Error('no clipboard');
    await clipboard.writeText(text);
    copied.value = true;
    fallback.value = null;
  } catch {
    copied.value = false;
    fallback.value = text;
    await nextTick();
    box.value?.focus();
    box.value?.select();
  }
}
</script>

<template>
  <div class="record">
    <button type="button" class="btn" @click="copy">Copy game record</button>
    <span v-if="copied" class="copied" role="status">Copied</span>
    <textarea
      v-if="fallback !== null"
      ref="box"
      class="record-text"
      readonly
      rows="6"
      aria-label="Game record"
      :value="fallback"
    />
  </div>
</template>
