<template>
  <DataTable
    :rows="records"
    :columns="columns"
    :row-key="rowKey"
    responsive="cards"
    table-class="table-resize-disabled"
  >
    <template #cell-worker="{ row }"
      ><span class="break-words" :title="row.runtime_id">{{ row.worker_name }}</span></template
    >
    <template #cell-status="{ row }">
      <span class="badge bg-surface-muted text-fg-subtle">{{
        row.stale ? "Stale" : row.observation.state
      }}</span>
      <span class="block text-xs text-fg-muted"
        >{{
          row.observation.error_summary ??
          (row.observation.cache_hit ? "Cache hit" : `${row.observation.duration_millis} ms`)
        }}<template v-if="row.observation.error_code">
          · {{ row.observation.error_code }}</template
        ></span
      >
    </template>
    <template #cell-environment="{ row }"
      ><code :title="row.observation.cache_identity">{{
        row.observation.cache_identity ? shortDigest(row.observation.cache_identity) : "Resolving"
      }}</code></template
    >
  </DataTable>
</template>
<script setup lang="ts">
import type { PackageWorkerPreparation } from "../../../core/domain/models";
import { shortDigest } from "../../../core/domain/models";
import DataTable, { type DataTableColumn } from "../shared/DataTable.vue";
defineProps<{ records: PackageWorkerPreparation[] }>();
const columns: DataTableColumn<PackageWorkerPreparation>[] = [
  {
    key: "worker",
    label: "Worker",
    value: (row: PackageWorkerPreparation) => row.worker_name,
    mobile: true,
  },
  {
    key: "status",
    label: "Status",
    value: (row: PackageWorkerPreparation) => (row.stale ? "Stale" : row.observation.state),
    mobile: true,
  },
  {
    key: "export",
    label: "Export",
    value: (row: PackageWorkerPreparation) => row.observation.binding.export_name,
    mobile: true,
  },
  {
    key: "environment",
    label: "Environment",
    value: (row: PackageWorkerPreparation) => row.observation.cache_identity,
    mobile: true,
  },
  {
    key: "updated",
    label: "Updated",
    value: (row: PackageWorkerPreparation) => row.observation.updated_at,
    mobile: true,
  },
];

function rowKey(row: PackageWorkerPreparation) {
  return `${row.replica_id}:${row.observation.binding.export_id}:${row.observation.cache_identity}`;
}
</script>
