<template>
  <div class="panel flex min-h-0 flex-col">
    <PanelHeader
      title="Packages"
      icon="box"
      eyebrow="Callable catalog"
      description="Browse provider actions and function exports together. Inspect contracts, runtime setup, versions, and worker preparation. Edit source with files and runinatorctl, then publish an archive."
    >
      <div class="btn-row">
        <button class="btn" :disabled="loading" @click="emit('refresh')">
          <LoadingSpinner v-if="loading" size="sm" label="Refreshing packages" /><Icon
            v-else
            name="refresh"
          /><span>Refresh</span></button
        ><button class="btn btn-primary" :disabled="!canManage" @click="emit('publish')">
          <Icon name="upload" /><span>Publish</span>
        </button>
      </div>
    </PanelHeader>
    <p v-if="error" class="error m-0 text-xs" role="alert">
      {{ error }} <button class="btn btn-sm" @click="emit('refresh')">Retry</button>
    </p>
    <div class="grid grid-cols-2 gap-2">
      <MetricCard label="Packages" :value="summary.packages" />
      <MetricCard label="Versioned packages" :value="summary.versionedPackages" /><MetricCard
        :label="query ? 'Matching callables' : 'Current callables'"
        :value="summary.callables"
      /><MetricCard label="Credential scopes" :value="summary.credentialScopes" />
    </div>
    <label class="grid gap-1 text-xs text-fg-muted"
      >Show<select v-model="kind" aria-label="Catalog filter">
        <option value="all">All callables</option>
        <option value="packages">Published packages</option>
        <option value="runtime">Runtime contracts</option>
      </select></label
    >
    <LoadingPanel v-if="loading && !matches.length" compact message="Loading callable catalog…" />
    <EmptyState
      v-else-if="!matches.length"
      compact
      :icon="error ? 'alert' : query ? 'search' : 'box'"
      :title="
        error
          ? 'Could not load catalog'
          : query
            ? 'No matching callables'
            : 'No packages or contracts'
      "
      :description="
        query ? `Nothing matches “${query}”.` : 'Publish a package archive or refresh the catalog.'
      "
      ><button v-if="query" class="btn" @click="emit('clearSearch')">
        Clear search
      </button></EmptyState
    >
    <div class="flex min-h-0 flex-1 flex-col gap-1 overflow-auto">
      <div v-for="match in matches" :key="match.item.id" class="grid gap-1">
        <button
          class="flex w-full min-w-0 flex-col gap-1 rounded-md border px-3 py-2 text-left hover:bg-surface-hover"
          :class="
            selectedId === match.item.id
              ? 'border-accent bg-accent-soft'
              : 'border-border-subtle bg-surface'
          "
          :aria-current="selectedId === match.item.id ? 'true' : undefined"
          @click="emit('select', match.item)"
        >
          <span class="block w-full truncate font-mono text-[13px] font-semibold">{{
            match.item.title
          }}</span
          ><span class="block w-full truncate text-[11px] text-fg-muted">{{
            match.item.package
              ? qualifiedPackageName(match.item.package)
              : "Runtime contract · read only"
          }}</span
          ><span v-if="match.item.package" class="text-[11px] text-fg-muted">{{
            match.item.package.latest_version != null
              ? `Latest v${match.item.package.latest_version}`
              : "No promoted latest version"
          }}</span
          ><span
            v-if="match.item.package?.description"
            class="block w-full truncate text-xs text-fg-muted"
            >{{ match.item.package.description }}</span
          >
        </button>
        <div
          v-if="query && match.callables.length"
          class="ml-3 grid gap-1 border-l border-border-subtle pl-2"
        >
          <button
            v-for="callable in match.callables"
            :key="callable.id"
            class="flex min-w-0 flex-wrap items-center gap-x-2 rounded-md border border-border-subtle bg-surface-subtle px-2 py-1.5 text-left text-xs hover:border-accent"
            :aria-label="`Inspect ${callable.action.function_name}${callable.version === null ? '' : ` in version ${callable.version}`}`"
            @click="emit('selectCallable', match.item, callable)"
          >
            <code class="min-w-0 flex-1 break-words">{{ callable.action.function_name }}</code
            ><span v-if="callable.version !== null" class="text-fg-muted"
              >v{{ callable.version }}</span
            ><span class="text-[11px] text-fg-muted"
              >{{ callable.action.parameters.length }}→{{ callable.action.results.length }}</span
            >
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
<script setup lang="ts">
import { computed } from "vue";
import { qualifiedPackageName } from "../../../core/domain/models";
import {
  summarizePackageCatalog,
  type PackageCallable,
  type PackageCatalogItem,
  type PackageCatalogMatch,
} from "../../../core/utils/package-catalog";
import EmptyState from "../shared/EmptyState.vue";
import Icon from "../shared/Icon.vue";
import LoadingPanel from "../shared/LoadingPanel.vue";
import LoadingSpinner from "../shared/LoadingSpinner.vue";
import MetricCard from "../shared/MetricCard.vue";
import PanelHeader from "../shared/PanelHeader.vue";
const props = defineProps<{
  matches: PackageCatalogMatch[];
  selectedId: string;
  query: string;
  loading: boolean;
  error: string | null;
  canManage: boolean;
}>();
const kind = defineModel<string>("kind", { required: true });
const emit = defineEmits<{
  refresh: [];
  publish: [];
  clearSearch: [];
  select: [item: PackageCatalogItem];
  selectCallable: [item: PackageCatalogItem, callable: PackageCallable];
}>();
const summary = computed(() => summarizePackageCatalog(props.matches));
</script>
