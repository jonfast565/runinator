<template>
  <details class="json-diff" :open="open">
    <summary>{{ title }}</summary>
    <div v-if="rows.length === 0" class="py-2 text-fg-faint italic">No differences</div>
    <DataTable v-else table-class="json-diff-table">
      <thead>
        <tr>
          <th>Path</th>
          <th class="cell-before">Before</th>
          <th class="cell-after">After</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="row in rows" :key="row.pointer" :class="row.kind">
          <td class="path">{{ row.path || "(root)" }}</td>
          <td class="cell-before">{{ formatValue(row.before) }}</td>
          <td class="cell-after">{{ formatValue(row.after) }}</td>
        </tr>
      </tbody>
    </DataTable>
  </details>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { diffJson } from "../../../core/utils/json-diff";
import { displayValue } from "../../../core/utils/values";

const props = defineProps<{
  before: unknown;
  after: unknown;
  title?: string;
  open?: boolean;
}>();

const title = computed(() => props.title ?? "Diff (input → output)");
const rows = computed(() => diffJson(props.before, props.after));

function formatValue(v: unknown): string {
  if (v === undefined) {
    return "—";
  }

  if (v === null) {
    return "null";
  }

  if (typeof v === "string") {
    return JSON.stringify(v);
  }

  if (typeof v === "object") {
    return JSON.stringify(v);
  }

  return displayValue(v);
}
</script>
