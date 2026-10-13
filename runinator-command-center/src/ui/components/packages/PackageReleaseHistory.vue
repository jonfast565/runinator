<template>
  <details class="grid gap-2">
    <summary class="cursor-pointer text-sm font-semibold">Version and export history</summary>
    <p class="hint">
      Compare immutable releases and inspect their contracts. Unversioned references resolve a
      promoted alias when compiling; existing workflows retain their exact bindings.
    </p>
    <DataTable
      :rows="history"
      :columns="columns"
      :row-key="releaseKey"
      responsive="cards"
      table-class="table-resize-disabled"
    >
      <template #cell-version="{ row }"
        ><button
          class="btn btn-sm"
          :aria-label="`Inspect version ${row.version.version}`"
          @click="emit('select', row.version.version)"
        >
          v{{ row.version.version }}
        </button></template
      >
      <template #cell-digest="{ row }"
        ><code class="break-all" :title="row.version.artifact_digest">{{
          shortDigest(row.version.artifact_digest)
        }}</code></template
      >
      <template #cell-exports="{ row }">
        <div class="grid gap-1">
          <button
            v-for="entry in row.exports"
            :key="entry.export_id"
            class="cursor-pointer border-0 bg-transparent p-0 text-left font-mono text-xs text-accent-text hover:underline"
            :aria-label="`Inspect ${entry.export_name} in version ${row.version.version}`"
            @click="emit('select', row.version.version, entry.export_name)"
          >
            {{ packageCallPath(entry) }}</button
          ><span v-if="!row.exports.length" class="text-xs text-fg-muted">No exports loaded.</span>
        </div>
      </template>
    </DataTable>
  </details>
</template>
<script setup lang="ts">
import { computed } from "vue";
import type {
  PackageAlias,
  PackageCatalogEntry,
  PackageVersion,
} from "../../../core/domain/models";
import { packageCallPath, shortDigest } from "../../../core/domain/models";
import {
  packageReleaseHistory,
  type PackageReleaseHistory,
} from "../../../core/utils/package-release-history";
import DataTable, { type DataTableColumn } from "../shared/DataTable.vue";
const props = defineProps<{
  versions: PackageVersion[];
  aliases: PackageAlias[];
  exports: PackageCatalogEntry[];
}>();
const emit = defineEmits<{ select: [version: number, name?: string] }>();
const history = computed(() => packageReleaseHistory(props.versions, props.aliases, props.exports));
const columns: DataTableColumn<PackageReleaseHistory>[] = [
  {
    key: "version",
    label: "Version",
    value: (row: PackageReleaseHistory) => row.version.version,
    mobile: true,
  },
  {
    key: "aliases",
    label: "Aliases",
    value: (row: PackageReleaseHistory) => row.aliases.join(", ") || "Unpromoted",
    mobile: true,
  },
  {
    key: "runtime",
    label: "Runtime",
    value: (row: PackageReleaseHistory) =>
      `${row.version.runtime.runtime} · ${row.version.runtime.execution ?? "container"}`,
    mobile: true,
  },
  {
    key: "digest",
    label: "Digest",
    value: (row: PackageReleaseHistory) => row.version.artifact_digest,
    mobile: true,
  },
  {
    key: "published",
    label: "Published",
    value: (row: PackageReleaseHistory) => row.version.created_at,
    mobile: true,
  },
  {
    key: "exports",
    label: "Exports",
    value: (row: PackageReleaseHistory) => row.exports.length,
    mobile: true,
  },
];

function releaseKey(release: PackageReleaseHistory) {
  return release.version.id;
}
</script>
