<script setup lang="ts">
// The board (spec 9.1): it draws a scene exactly as given, in the prototype's layer order with the rules
// demo's supports and chips added, every label above every line, and says what was tapped. It depends
// only on its props, so any screen can reuse it.
import HopliteGlyph from './HopliteGlyph.vue';
import type { Scene } from './scene';
import { type Tap, tapOf } from './tap';

defineProps<{ scene: Scene; label: string }>();
const emit = defineEmits<{ tap: [tap: Tap]; hover: [action: string | null] }>();

// Hovering a corner target with a mouse previews it; touch never hovers (spec 9.4).
let hovered: string | null = null;
function hover(action: string | null): void {
  if (action === hovered) return;
  hovered = action;
  emit('hover', action);
}
function onPointerMove(event: PointerEvent): void {
  if (event.pointerType !== 'mouse') return;
  const tap = tapOf(event.target);
  hover(tap.kind === 'kite' ? tap.action : null);
}
</script>

<template>
  <svg
    :viewBox="scene.viewBox"
    :class="{ 'anim-in': scene.animateIn, 'acting-sparta': scene.acting === 'S' }"
    role="img"
    :aria-label="label"
    @click="emit('tap', tapOf($event.target))"
    @pointermove="onPointerMove"
    @pointerleave="hover(null)"
  >
    <polygon
      v-for="t in scene.tiles"
      :key="t.name"
      :class="t.cls"
      :points="t.points"
      :data-tile="t.name"
    />
    <polygon class="centre-ring" :points="scene.centreRing" />
    <polygon v-for="p in scene.last" :key="p" class="last" :points="p" />
    <text v-for="t in scene.names" :key="`name${t.name}`" class="tname" :x="t.x" :y="t.y">
      {{ t.name }}
    </text>
    <line
      v-for="(l, i) in scene.links"
      :key="`link${i}`"
      :class="l.foe ? 'link foe' : 'link'"
      :x1="l.x1"
      :y1="l.y1"
      :x2="l.x2"
      :y2="l.y2"
    />
    <g
      v-for="(s, i) in scene.supports"
      :key="`support${i}`"
      :class="s.foe ? 'support foe' : 'support'"
    >
      <line :x1="s.x1" :y1="s.y1" :x2="s.x2" :y2="s.y2" />
      <polygon :points="s.head" />
    </g>
    <HopliteGlyph v-for="g in scene.glyphs" :key="g.id" :glyph="g" />
    <line
      v-for="(c, i) in scene.crosses"
      :key="`cross${i}`"
      class="cross draw"
      :x1="c.x1"
      :y1="c.y1"
      :x2="c.x2"
      :y2="c.y2"
    />
    <line
      v-if="scene.path"
      class="path"
      :x1="scene.path.x1"
      :y1="scene.path.y1"
      :x2="scene.path.x2"
      :y2="scene.path.y2"
    />
    <HopliteGlyph v-if="scene.ghost" :glyph="scene.ghost" ghost />
    <g v-for="(a, i) in scene.strikes" :key="`strike${i}`" :class="['strike', a.cls]">
      <line class="arrow-halo" :x1="a.x1" :y1="a.y1" :x2="a.x2" :y2="a.y2" />
      <line class="arrow-line" :x1="a.x1" :y1="a.y1" :x2="a.x2" :y2="a.y2" />
      <polygon class="arrow-head" :points="a.head" />
    </g>
    <text v-for="([x, y], i) in scene.marks" :key="`mark${i}`" class="qmark" :x="x" :y="y">?</text>
    <circle
      v-for="([x, y], i) in scene.rings"
      :key="`ring${i}`"
      class="target-ring"
      :cx="x"
      :cy="y"
      r="19"
    />
    <template v-for="k in scene.kites" :key="k.action">
      <polygon
        :class="k.on ? 'kite on' : 'kite'"
        :points="k.points"
        :data-tile="k.tile"
        :data-facing="k.facing"
        :data-action="k.action"
      />
      <polygon class="chev" :points="k.chevron" />
    </template>
    <g v-for="(c, i) in scene.chips" :key="`bonus${i}`" :class="['bonus', c.kind]">
      <rect :x="c.x" :y="c.y" :width="c.width" :height="c.height" rx="3.5" />
      <circle v-if="c.kind === 'armor'" class="icon" :cx="c.icon[0]" :cy="c.icon[1]" r="2.4" />
      <polygon v-else class="icon" :points="c.triangle" />
      <text :x="c.textX" :y="c.textY">{{ c.text }}</text>
    </g>
    <text
      v-for="h in scene.health"
      :key="`hp${h.id}`"
      :class="h.pop ? 'hp pop' : 'hp'"
      :x="h.x"
      :y="h.y"
      :data-hp="h.id"
    >
      {{ h.value }}
    </text>
    <g
      v-for="(b, i) in scene.badges"
      :key="`badge${i}`"
      :class="['badge', { zero: b.zero, range: b.range }]"
    >
      <rect :x="b.x" :y="b.y" :width="b.width" :height="b.height" rx="4" />
      <text :x="b.textX" :y="b.textY">{{ b.text }}</text>
    </g>
    <g
      v-for="(sp, i) in scene.sparks"
      :key="`spark${i}`"
      :class="sp.blocked ? 'spark blocked' : 'spark'"
      :opacity="sp.opacity"
    >
      <line v-for="(l, j) in sp.lines" :key="j" :x1="l.x1" :y1="l.y1" :x2="l.x2" :y2="l.y2" />
    </g>
  </svg>
</template>
