<script setup lang="ts">
// A hoplite as the prototype draws it (spec 9.1): a round shield with a wedge pointing at the faced
// corner, carrying α for Athens or Λ for Sparta. The lunge and aim groups carry the spear jab.
import { WEDGE } from './geometry';
import type { SceneGlyph } from './scene';

defineProps<{ glyph: SceneGlyph; ghost?: boolean }>();
</script>

<template>
  <g
    :class="['glyph', glyph.side === 'A' ? 'g-you' : 'g-foe', glyph.cls]"
    :transform="`translate(${glyph.x} ${glyph.y})`"
    :data-piece="ghost ? undefined : glyph.id"
    :data-tile="glyph.tile"
    :data-kind="ghost ? 'ghost' : undefined"
  >
    <g class="lunge" :transform="glyph.lunge">
      <g class="aim" :transform="glyph.aim">
        <path class="wedge" :d="WEDGE" />
        <circle :class="glyph.clang ? 'shield clang' : 'shield'" r="12.5" />
        <circle class="rim" r="8.3" />
      </g>
      <text class="mark" y="4.2">{{ glyph.side === 'A' ? 'α' : 'Λ' }}</text>
    </g>
  </g>
</template>
