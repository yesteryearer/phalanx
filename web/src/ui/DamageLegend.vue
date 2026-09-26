<script setup lang="ts">
// The legend under the board (spec 9.1): the v1 damage table (spec 3.3), which the game teaches while the
// engine uses the formula, and what each mark on the board means, drawn as the board draws it.
import HopliteGlyph from '../board/HopliteGlyph.vue';
import { S, arrow, hexPoints } from '../board/geometry';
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
const STRIKES = [
  { cls: '', text: 'Strike' },
  { cls: 'blocked', text: 'Strike stopped at 0' },
  { cls: 'maybe', text: 'Possible strike, target still to choose' },
] as const;
</script>

<template>
  <section class="key" aria-label="Legend">
    <table class="damage">
      <caption class="h-small">
        Damage by where the strike lands
      </caption>
      <thead>
        <tr>
          <td />
          <th scope="col">Front</th>
          <th scope="col">Side</th>
          <th scope="col">Rear</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <th scope="row">Striker alone</th>
          <td>0</td>
          <td>1</td>
          <td>2</td>
        </tr>
        <tr>
          <th scope="row">Striker in a wall</th>
          <td>1</td>
          <td>2</td>
          <td>3</td>
        </tr>
      </tbody>
    </table>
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
            <g class="badge">
              <rect x="-13" y="-7.5" width="26" height="15" rx="4" />
              <text x="0" y="3.8">1–2</text>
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
