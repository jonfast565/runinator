<template>
  <div class="metric-card">
    <span class="truncate text-xs font-medium tracking-wide text-fg-muted uppercase">{{
      label
    }}</span>
    <strong class="truncate text-lg font-semibold text-fg" :class="valueClass">
      <slot>{{ value }}</slot>
    </strong>
  </div>
</template>

<script setup lang="ts">
// compact summary tile used in list-panel dashboards (workflows, runs, secrets, …).
withDefaults(
  defineProps<{
    label: string;
    value?: string | number | null;
    valueClass?: string;
  }>(),
  {
    value: undefined,
    valueClass: undefined,
  },
);
</script>
