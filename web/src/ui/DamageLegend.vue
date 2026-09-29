<script setup lang="ts">
// The legend under the board (spec 9.1): the damage rule in one line, and what each mark on the board
// means, drawn as the board draws it.
import HopliteGlyph from '../board/HopliteGlyph.vue';
import { S, arrow, badgeBox, chipBox, hexPoints, link } from '../board/geometry';
import type { SceneGlyph } from '../board/scene';

const glyph = (side: 'A' | 'S'): SceneGlyph => ({
  id: 0,
  side,
  tile: '',
  x: 0,
  y: 0,
  lunge: 'translate(0 0)',
  aim: side === 'A' ? 'rotate(270)' : 'rotate(90)',
  cls: '',
  clang: false,
});
const line = arrow([-30, 0], [30, 0], 0);
const wall = link([-30, 0], [30, 0]);
const STRIKES = [
  { cls: '', text: 'Strike' },
  { cls: 'blocked', text: 'Strike on a hoplite that takes nothing' },
  { cls: 'maybe', text: 'Possible strike, target still to choose' },
] as const;
/** A chip centred on the origin, as the board draws it beside a hoplite. */
const chip = (kind: 'armor' | 'attack', text: string) => {
  const width = 13 + 5.2 * text.length;
  return chipBox([kind === 'armor' ? -7 - width / 2 : 7 + width / 2, -20], kind, text);
};
const armor = chip('armor', '2');
const attack = chip('attack', '1½');
const badge = badgeBox([-18.5, 16], '1–2');
</script>

<template>
  <section class="key" aria-label="Legend">
    <p class="rule">
      From each direction, a hoplite takes the attacks that land on it from there, added up, less
      its armor that way (front 1 and its walls, side 0, rear −1), rounded down.
    </p>
    <ul class="legend">
      <li>
        <span class="lg"
          ><svg viewBox="-26 -26 52 52" aria-hidden="true">
            <HopliteGlyph :glyph="glyph('A')" /></svg></span
        >Athens (α)
      </li>
      <li>
        <span class="lg"
          ><svg viewBox="-26 -26 52 52" aria-hidden="true">
            <HopliteGlyph :glyph="glyph('S')" /></svg></span
        >Sparta (Λ)
      </li>
      <li>
        <span class="lg">
          <svg viewBox="-20 -16 40 32" aria-hidden="true">
            <line class="link" :x1="wall.x1" :y1="wall.y1" :x2="wall.x2" :y2="wall.y2" />
          </svg> </span
        >Wall
      </li>
      <li>
        <span class="lg">
          <svg viewBox="-20 -16 40 32" aria-hidden="true">
            <g class="support">
              <line :x1="line.x1" :y1="line.y1" :x2="line.x2" :y2="line.y2" />
              <polygon :points="line.head" />
            </g>
          </svg> </span
        >Support, toward the hoplite it backs
      </li>
      <li v-for="s in STRIKES" :key="s.text">
        <span class="lg">
          <svg viewBox="-20 -16 40 32" aria-hidden="true">
            <g :class="['strike', s.cls]">
              <line class="arrow-halo" :x1="line.x1" :y1="line.y1" :x2="line.x2" :y2="line.y2" />
              <line class="arrow-line" :x1="line.x1" :y1="line.y1" :x2="line.x2" :y2="line.y2" />
              <polygon class="arrow-head" :points="line.head" />
            </g>
          </svg> </span
        >{{ s.text }}
      </li>
      <li>
        <span class="lg">
          <svg viewBox="-20 -16 40 32" aria-hidden="true">
            <g class="bonus armor">
              <rect
                :x="armor.x"
                :y="armor.y"
                :width="armor.width"
                :height="armor.height"
                rx="3.5"
              />
              <circle class="icon" :cx="armor.icon[0]" :cy="armor.icon[1]" r="2.4" />
              <text :x="armor.textX" :y="armor.textY">2</text>
            </g>
          </svg> </span
        >Front armor from walls: +1 for each flank with a partner
      </li>
      <li>
        <span class="lg">
          <svg viewBox="-20 -16 40 32" aria-hidden="true">
            <g class="bonus attack">
              <rect
                :x="attack.x"
                :y="attack.y"
                :width="attack.width"
                :height="attack.height"
                rx="3.5"
              />
              <polygon class="icon" :points="attack.triangle" />
              <text :x="attack.textX" :y="attack.textY">1½</text>
            </g>
          </svg> </span
        >Attack: +½ for each supporter, and +1 on the centre
      </li>
      <li>
        <span class="lg">
          <svg viewBox="-20 -16 40 32" aria-hidden="true">
            <g class="badge range">
              <rect :x="badge.x" :y="badge.y" :width="badge.width" :height="badge.height" rx="4" />
              <text :x="badge.textX" :y="badge.textY">1–2</text>
            </g>
          </svg> </span
        >Damage the hoplite takes
      </li>
      <li>
        <span class="lg">
          <svg viewBox="-30 -34 60 68" aria-hidden="true">
            <polygon class="tile centre" :points="hexPoints([0, 0])" />
            <polygon class="centre-ring" :points="hexPoints([0, 0], S - 6)" />
          </svg> </span
        >Centre tile
      </li>
    </ul>
  </section>
</template>
