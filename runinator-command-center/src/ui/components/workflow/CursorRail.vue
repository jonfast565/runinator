<template>
  <div v-if="markers.length" class="cursor-rail mb-2">
    <div class="mb-1 flex items-center justify-between">
      <span class="text-2xs uppercase tracking-wide text-muted">
        Threads of control ({{ markers.length }})
      </span>
      <label class="flex items-center gap-1 text-2xs text-muted">
        <input v-model="followCursor" type="checkbox" class="h-3 w-3" />
        <span>Follow</span>
      </label>
    </div>

    <ul class="flex flex-col gap-1">
      <li
        v-for="marker in markers"
        :key="marker.id"
        class="cursor-row"
        :class="{
          'cursor-row-selected': marker.selected,
        }"
        @click="select(marker.id)"
      >
        <span class="cursor-swatch" :style="{ background: cursorColor(marker.paletteIndex) }" />
        <span class="cursor-label" :title="marker.label">{{ marker.label }}</span>
        <span class="cursor-node" :title="marker.nodeId">{{ marker.nodeId }}</span>
        <span class="cursor-state" :class="marker.paused ? 'is-paused' : 'is-running'">
          {{ marker.paused ? "paused" : "running" }}
        </span>

        <span class="ml-auto flex items-center gap-1">
          <button
            class="btn btn-2xs"
            :disabled="!marker.paused"
            title="Step this branch one node"
            @click.stop="stepOne(marker.id)"
          >
            Step
          </button>
          <button
            class="btn btn-2xs"
            :disabled="!marker.paused"
            title="Continue this branch"
            @click.stop="continueOne(marker.id)"
          >
            Continue
          </button>
        </span>
      </li>
    </ul>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { cursorColor } from "../../../core/domain/models";
import { useWorkflowsStore } from "../../adapters/pinia/workflows";

const workflows = useWorkflowsStore();

/**
 * follow the *selected* branch only. the run graph used to recentre on every change of the single
 * `current_node_id`; with several branches stepping independently that fires constantly, so the
 * camera is opt-in and scoped to one thread of control.
 */
const followCursor = computed({
  get: () => workflows.followCursor,
  set: (value: boolean) => {
    workflows.setFollowCursor(value);
  },
});

const markers = computed(() => workflows.cursorMarkers);

function select(cursorId: string) {
  workflows.selectCursor(cursorId);
}

function stepOne(cursorId: string) {
  workflows.selectCursor(cursorId);
  void workflows.stepSelectedWorkflowRun();
}

function continueOne(cursorId: string) {
  workflows.selectCursor(cursorId);
  void workflows.continueSelectedWorkflowRun();
}
</script>

<style scoped>
.cursor-row {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.25rem 0.375rem;
  border-radius: 0;
  border: 1px solid transparent;
  cursor: pointer;
  font-size: var(--text-label);
}

.cursor-row:hover {
  background: var(--surface-hover, rgba(127, 127, 127, 0.12));
}

.cursor-row-selected {
  border-color: var(--accent, #f59e0b);
  background: var(--surface-hover, rgba(127, 127, 127, 0.14));
}

.cursor-swatch {
  width: 0.5rem;
  height: 0.5rem;
  border-radius: var(--radius-round);
  flex: none;
}

.cursor-label {
  font-weight: var(--weight-semibold);
  max-width: 9rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cursor-node {
  color: var(--text-muted, #9ca3af);
  max-width: 8rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* an armed node is the one place a "what if" branch reaches the outside world; make it read as a
   live state rather than another idle button. */
.btn.is-armed {
  border-color: var(--danger-fg);
  color: var(--danger-fg);
}

.cursor-state.is-paused {
  color: var(--accent, #f59e0b);
}

.cursor-state.is-running {
  color: var(--text-muted, #9ca3af);
}
</style>
