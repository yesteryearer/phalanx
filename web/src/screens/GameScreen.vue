<script setup lang="ts">
// The game screen (spec 9.3): the phase bar and the board, and beside them the turn, the score, what to
// do, the lock-in chips, the controls, the moves and the record, with the damage legend below.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';

import HexBoard from '../board/HexBoard.vue';
import { matchup, sideName, verdict } from '../game/format';
import type { useGame } from '../game/useGame';
import DamageLegend from '../ui/DamageLegend.vue';
import GameOverPanel from '../ui/GameOverPanel.vue';
import MoveList from '../ui/MoveList.vue';
import PhaseBar from '../ui/PhaseBar.vue';
import RecordCopy from '../ui/RecordCopy.vue';
import ScorePanel from '../ui/ScorePanel.vue';

const props = defineProps<{ game: ReturnType<typeof useGame> }>();
const emit = defineEmits<{ rematch: []; home: [] }>();
const {
  scene,
  status,
  phases,
  chips,
  controls,
  turn,
  score,
  tree,
  browsing,
  over,
  failed,
  notice,
  opponent,
} = props.game;

// Closing the Game over panel leaves the finished game on screen; a new result opens it again.
const closed = ref(false);
watch(over, () => (closed.value = false));
// The result, or a stopped engine, covers the game: nothing behind it takes keys, taps or the focus.
const covered = computed(() => failed.value || (over.value !== null && !closed.value));

// Enter ends the turn or locks in and Esc cancels (spec 9.8), unless a control has the focus; the arrow
// keys step through the moves (spec 9.3), unless a text field has it.
function onKey(event: KeyboardEvent): void {
  const { key, target } = event;
  if (covered.value) return;
  const within = (selector: string) =>
    target instanceof Element && target.closest(selector) !== null;
  if (key === 'Enter' || key === 'Escape') {
    if (within('button, input, select, textarea')) return;
  } else if (key === 'ArrowLeft' || key === 'ArrowRight') {
    if (within('input, select, textarea')) return;
  } else return;
  event.preventDefault();
  props.game.key(key);
}
onMounted(() => {
  document.addEventListener('keydown', onKey);
});
onBeforeUnmount(() => {
  document.removeEventListener('keydown', onKey);
});
</script>

<template>
  <main class="wrap game">
    <div class="play" :inert="covered">
      <PhaseBar :classes="phases" />
      <div class="board">
        <HexBoard
          v-if="scene"
          :scene="scene"
          :label="`The board. ${status}`"
          @tap="game.tap"
          @hover="game.hover"
        />
      </div>
      <div class="side">
        <p v-if="opponent" class="matchup">
          {{ matchup(opponent.human, opponent.simulations) }}
        </p>
        <p v-if="turn" class="turn">
          Round {{ turn.round }} of {{ turn.of }} · {{ sideName(turn.side) }} to move
        </p>
        <ScorePanel
          v-if="score"
          :points="score.points"
          :pieces="score.pieces"
          :to-win="score.toWin"
        />
        <p v-if="browsing" class="looking">{{ browsing }}</p>
        <p class="say" aria-live="polite">{{ status }}</p>
        <p v-if="notice" class="notice" role="alert">{{ notice }}</p>
        <div class="chips">
          <span
            v-for="chip in chips"
            :key="chip.side"
            :class="['chip', chip.side === 'A' ? 'athens' : 'sparta']"
            >{{ chip.text }}</span
          >
        </div>
        <div class="buttons">
          <button
            v-if="controls.endTurn.shown"
            type="button"
            class="btn primary"
            :disabled="!controls.endTurn.enabled"
            @click="game.endTurn"
          >
            End turn
          </button>
          <button
            v-if="controls.lock.shown"
            type="button"
            class="btn primary"
            :disabled="!controls.lock.enabled"
            @click="game.lockIn"
          >
            Lock in
          </button>
          <button
            v-if="controls.cancel.shown"
            type="button"
            class="btn"
            :disabled="!controls.cancel.enabled"
            @click="game.cancel"
          >
            Cancel
          </button>
          <button
            v-if="controls.undo.shown"
            type="button"
            class="btn"
            :disabled="!controls.undo.enabled"
            @click="game.undo"
          >
            Undo
          </button>
          <button v-if="controls.back.shown" type="button" class="btn" @click="game.back">
            Back to the game
          </button>
        </div>
        <p class="keys">
          <kbd>Enter</kbd> ends the turn or locks in · <kbd>Esc</kbd> cancels · <kbd>←</kbd>
          <kbd>→</kbd> step through the moves
        </p>
        <MoveList
          :rows="tree.rows"
          :current="tree.current"
          :pending="tree.pending"
          @select="game.select"
        />
        <RecordCopy :record="game.record" />
      </div>
    </div>
    <DamageLegend />
    <div v-if="over && !closed" class="curtain">
      <GameOverPanel
        :words="over.words"
        :headline="opponent ? verdict(over.result, opponent.human) : null"
        :record="game.record"
        @rematch="emit('rematch')"
        @home="emit('home')"
        @close="closed = true"
      />
    </div>
    <div v-if="failed" class="curtain">
      <section class="verdict" role="alert">
        <h2>The game engine stopped working</h2>
        <p>Reload the page to start again.</p>
      </section>
    </div>
  </main>
</template>
