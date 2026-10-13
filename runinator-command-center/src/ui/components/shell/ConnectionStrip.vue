<template>
  <div ref="root" class="relative shrink-0">
    <button
      class="inline-flex items-center gap-1.5 rounded-pill px-2.5 py-1 text-xs transition-colors"
      :class="chipToneClass"
      aria-label="Connection status"
      :aria-expanded="popoverOpen"
      :title="`${app.serviceLabel} · ${app.eventStreamLabel}`"
      @click="popoverOpen = !popoverOpen"
      @keydown.esc="popoverOpen = false"
    >
      <span class="size-1.5 rounded-full bg-current"></span>
      <span>{{ connectionLabel }}</span>
    </button>
    <div
      v-if="popoverOpen"
      class="ui-fade-up absolute top-[calc(100%+8px)] right-0 z-[45] flex w-max max-w-[78vw] flex-col gap-2 rounded-lg border border-border bg-surface px-3 py-2.5 text-xs shadow-modal"
      role="status"
    >
      <span class="max-w-full break-all text-fg-muted">{{ app.serviceLabel }}</span>
      <span>{{ app.eventStreamLabel }}</span>
      <span v-if="!app.isRealtime && app.lastRefreshAt" class="text-fg-faint">
        Last refresh: {{ app.lastRefreshText }}
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useAppStore } from "../../adapters/pinia/app";

const app = useAppStore();
const root = ref<HTMLElement | null>(null);
const popoverOpen = ref(false);

function onDocumentClick(event: MouseEvent) {
  if (popoverOpen.value && root.value && !root.value.contains(event.target as Node)) {
    popoverOpen.value = false;
  }
}

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
});
onBeforeUnmount(() => {
  document.removeEventListener("click", onDocumentClick);
});

const chipToneClass = computed(() => {
  if (app.serviceConnected) {
    return "bg-success-bg text-success-fg";
  }

  if (app.serviceKnown) {
    return "bg-danger-bg text-danger-fg";
  }

  return "bg-warning-bg text-warning-fg";
});

const connectionLabel = computed(() => {
  if (app.serviceConnected) {
    return "Connected";
  }

  return app.serviceKnown ? "Offline" : "Connecting";
});
</script>
