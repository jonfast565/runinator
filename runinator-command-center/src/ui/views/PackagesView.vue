<template>
  <section class="pane h-full overflow-hidden">
    <SplitPane
      class="h-full w-full"
      storage-key="command-center.packages.split"
      :initial-first-pct="34"
      :min-first="280"
      :min-second="420"
      collapsible-second
      mobile-mode="toggle"
      toggle-at="tablet"
      :mobile-detail-active="!!selectedItem"
    >
      <template #first>
        <PackageCatalogList
          v-model:kind="kind"
          :matches="matches"
          :selected-id="selectedId"
          :query="app.normalizedSearch"
          :loading="refreshing"
          :error="packages.refreshError || providers.error"
          :can-manage="canManage"
          @refresh="refresh"
          @publish="publishing = true"
          @clear-search="app.searchQuery = ''"
          @select="selectItem"
          @select-callable="selectCallable"
        />
      </template>
      <template #second>
        <div class="panel details package-documentation">
          <MobileBackBar show-at="tablet" label="Back to packages" @back="clearSelection" />
          <EmptyState
            v-if="!selectedItem"
            icon="box"
            title="No package selected"
            description="Choose a package or runtime contract to inspect its callables."
          />
          <template v-else>
            <div class="detail-header">
              <div class="min-w-0">
                <h2 class="m-0 break-words text-lg font-semibold">{{ selectedItem.title }}</h2>
                <p class="hint m-0">
                  {{
                    selectedItem.package
                      ? qualifiedPackageName(selectedItem.package)
                      : "Runtime contract · no published package"
                  }}
                </p>
              </div>
              <div v-if="selectedItem.package" class="btn-row shrink-0 self-center">
                <button
                  class="btn btn-primary"
                  :disabled="!canManage || !currentVersion"
                  @click="editSource"
                >
                  <Icon name="edit" />Edit source
                </button>
                <button
                  class="btn btn-danger"
                  :disabled="!canManage || !packages.selectedPackage"
                  @click="packages.removeSelected"
                >
                  <Icon name="trash" />Archive
                </button>
              </div>
            </div>
            <p v-if="selectedItem.package?.description" class="hint m-0">
              {{ selectedItem.package.description }}
            </p>
            <LoadingPanel
              v-if="selectedItem.package && !packages.selectedPackage && !packages.detailError"
              compact
              message="Loading package details…"
            />
            <p v-if="packages.detailError" class="error text-xs" role="alert">
              {{ packages.detailError }}
              <button class="btn btn-sm" @click="selectItem(selectedItem)">Retry details</button>
            </p>
            <nav
              class="flex flex-wrap gap-1 border-b border-border pb-2"
              aria-label="Package sections"
            >
              <button
                class="btn btn-sm"
                :class="{ selected: detailTab === 'api' }"
                :aria-pressed="detailTab === 'api'"
                @click="detailTab = 'api'"
              >
                API reference
              </button>
              <button
                v-if="selectedItem.package"
                class="btn btn-sm"
                :class="{ selected: detailTab === 'releases' }"
                :aria-pressed="detailTab === 'releases'"
                @click="detailTab = 'releases'"
              >
                Releases and aliases
              </button>
              <button
                v-if="selectedItem.package"
                class="btn btn-sm"
                :class="{ selected: detailTab === 'runtime' }"
                :aria-pressed="detailTab === 'runtime'"
                @click="detailTab = 'runtime'"
              >
                Runtime and environment
              </button>
            </nav>
            <template v-if="packages.selectedPackage && selectedItem.package">
              <label class="grid gap-1 text-xs text-fg-muted"
                >Version<select v-model.number="selectedVersion" aria-label="Version">
                  <option v-for="version in versions" :key="version.id" :value="version.version">
                    v{{ version.version
                    }}{{
                      version.version === packages.selectedPackage.latest_version
                        ? " · newest"
                        : ""
                    }}{{
                      aliases
                        .filter((alias) => alias.version === version.version)
                        .map((alias) => ` · ${alias.name}`)
                        .join("")
                    }}
                  </option>
                </select></label
              >
              <p v-if="!aliases.some((alias) => alias.name === 'latest')" class="hint m-0">
                No latest alias is promoted. Select a version to inspect its exports.
              </p>
              <div v-show="detailTab === 'releases'" class="grid gap-4">
                <details class="grid gap-2" open>
                  <summary class="cursor-pointer text-sm font-semibold">
                    Aliases and promotion
                    <span class="badge bg-surface-muted text-fg-muted">{{ aliases.length }}</span>
                  </summary>
                  <p class="hint">
                    Moving an alias changes future resolution. Compiled workflows retain their
                    pinned versions.
                  </p>
                  <DataTable
                    ><thead>
                      <tr>
                        <th>Alias</th>
                        <th>Version</th>
                        <th></th>
                      </tr>
                    </thead>
                    <tbody>
                      <tr v-for="alias in aliases" :key="alias.id">
                        <td class="font-mono">{{ alias.name }}</td>
                        <td>{{ alias.version }}</td>
                        <td>
                          <button
                            class="btn btn-sm"
                            :disabled="!canManage"
                            @click="packages.removeAlias(alias.name)"
                          >
                            <Icon name="trash" />
                          </button>
                        </td>
                      </tr>
                      <tr v-if="!aliases.length">
                        <td colspan="3">No promoted aliases.</td>
                      </tr>
                    </tbody></DataTable
                  >
                  <form class="mt-2 flex flex-wrap items-end gap-2" @submit.prevent="promote">
                    <label class="grid gap-1 text-xs text-fg-muted"
                      >Alias<input
                        v-model.trim="promoteAlias"
                        required
                        maxlength="64"
                        pattern="[A-Za-z][A-Za-z0-9_-]*"
                        placeholder="production" /></label
                    ><button
                      class="btn btn-primary"
                      type="submit"
                      :disabled="!canManage || !!aliasError || selectedVersion === null"
                    >
                      Promote v{{ selectedVersion }}
                    </button>
                  </form>
                  <p v-if="aliasError" class="error text-xs">{{ aliasError }}</p>
                </details>
                <PackageReleaseHistory
                  :versions="versions"
                  :aliases="aliases"
                  :exports="selectedItem.exports"
                  @select="inspectRelease"
                />
              </div>
            </template>
            <section
              v-if="detailTab === 'api' && (!selectedItem.package || packages.selectedPackage)"
              class="grid gap-2"
              aria-label="Callable exports"
            >
              <div class="api-shell">
                <div class="api-layout">
                  <nav class="api-index" aria-label="Package functions">
                    <button
                      class="api-index-link"
                      :aria-current="!selectedExport ? 'page' : undefined"
                      @click="selectedExport = ''"
                    >
                      Overview
                    </button>
                    <span class="mt-2 text-xs font-medium uppercase tracking-wide text-fg-muted"
                      >Functions</span
                    >
                    <button
                      v-for="action in actions"
                      :key="action.function_name"
                      class="api-index-link font-mono"
                      :aria-current="selectedExport === action.function_name ? 'page' : undefined"
                      @click="selectedExport = action.function_name"
                    >
                      {{ action.function_name }}
                    </button>
                  </nav>
                  <div class="min-w-0">
                    <PackageOverview
                      v-if="!selectedExport && currentProvider"
                      :provider="currentProvider"
                      @select="selectedExport = $event"
                    />
                    <template v-if="currentAction && currentProvider">
                      <PackageContractDetail
                        :provider="currentProvider"
                        :action="currentAction"
                        :entry="currentCallable?.entry"
                        @back="selectedExport = ''"
                      />
                    </template>
                  </div>
                </div>
              </div>
            </section>
            <section
              v-if="detailTab === 'runtime' && selectedItem.package && currentVersion"
              class="grid gap-4"
              aria-label="Worker preparation"
            >
              <PackageRuntimeDetails :version="currentVersion" />
              <button
                class="btn justify-start"
                :aria-expanded="preparationVisible"
                @click="preparationVisible = !preparationVisible"
              >
                <Icon name="gear" />Worker preparation
              </button>
              <template v-if="preparationVisible">
                <p class="hint m-0">
                  Observed during normal calls and refreshed from worker heartbeats. Ready applies
                  to this worker and cache identity.
                </p>
                <p v-if="packages.preparationError" class="error text-xs" role="alert">
                  {{ packages.preparationError }}
                  <button class="btn btn-sm" @click="packages.refreshPreparations">Retry</button>
                </p>
                <p v-if="!preparations.length" class="hint m-0">
                  Not observed for this version{{ selectedExport ? " and export" : "" }}. A
                  published package has no global build-ready state.
                </p>
                <PackagePreparationDetails v-else :records="preparations" />
              </template>
            </section>
          </template>
        </div>
      </template>
    </SplitPane>
    <PublishPackageDialog v-if="publishing" @close="publishing = false" />
    <PackageSourceEditor
      v-if="editingSource"
      :pkg="editingSource.pkg"
      :version="editingSource.version"
      :can-manage="canManage"
      @close="editingSource = null"
      @published="sourcePublished"
    />
  </section>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { PackageCatalogItem, PackageCallable } from "../../core/utils/package-catalog";
import {
  packageCallables,
  packageVersionProvider,
  preferredPackageVersion,
  resolvePackageFocus,
  searchPackageCatalog,
  unifiedPackageCatalog,
} from "../../core/utils/package-catalog";
import { qualifiedPackageName } from "../../core/domain/models";
import type { CodePackage, PackageVersion } from "../../core/domain/models";
import { usePackagesStore } from "../adapters/pinia/packages";
import { useOrgsStore } from "../adapters/pinia/orgs";
import { useProvidersStore } from "../adapters/pinia/providers";
import { useAppStore } from "../adapters/pinia/app";
import { useCan } from "../composables/useCan";
import DataTable from "../components/shared/DataTable.vue";
import EmptyState from "../components/shared/EmptyState.vue";
import Icon from "../components/shared/Icon.vue";
import LoadingPanel from "../components/shared/LoadingPanel.vue";
import MobileBackBar from "../components/shared/MobileBackBar.vue";
import SplitPane from "../components/shared/SplitPane.vue";
import PackageCatalogList from "../components/packages/PackageCatalogList.vue";
import PackageOverview from "../components/packages/PackageOverview.vue";
import PackageReleaseHistory from "../components/packages/PackageReleaseHistory.vue";
import PublishPackageDialog from "../components/packages/PublishPackageDialog.vue";
import PackageRuntimeDetails from "../components/packages/PackageRuntimeDetails.vue";
import PackagePreparationDetails from "../components/packages/PackagePreparationDetails.vue";
import PackageContractDetail from "../components/packages/PackageContractDetail.vue";
import PackageSourceEditor from "../components/packages/PackageSourceEditor.vue";

const packages = usePackagesStore();
const orgs = useOrgsStore();
const providers = useProvidersStore();
const app = useAppStore();
const { can } = useCan();
const canManage = computed(() => can("packages:manage"));
const kind = ref("all");
const selectedId = ref("");
const selectedVersion = ref<number | null>(null);
const selectedExport = ref("");
const detailTab = ref<"api" | "releases" | "runtime">("api");
const publishing = ref(false);
const editingSource = ref<{ pkg: CodePackage; version: PackageVersion } | null>(null);
const refreshing = ref(false);
const preparationVisible = ref(true);
const promoteAlias = ref("production");
const allItems = computed(() =>
  unifiedPackageCatalog(packages.packages, packages.catalog, providers.providers),
);
const matches = computed(() =>
  searchPackageCatalog(allItems.value, app.normalizedSearch).filter(
    (match) =>
      kind.value === "all" ||
      (kind.value === "packages" ? !!match.item.package : !match.item.package),
  ),
);
const selectedItem = computed(
  () => allItems.value.find((item) => item.id === selectedId.value) ?? null,
);
const versions = computed(() =>
  [...(packages.selectedPackage?.versions ?? [])].sort((a, b) => b.version - a.version),
);
const aliases = computed(() => packages.selectedPackage?.aliases ?? []);
const currentVersion = computed(() =>
  versions.value.find((version) => version.version === selectedVersion.value),
);
const actions = computed(() =>
  selectedItem.value
    ? packageCallables(selectedItem.value, selectedVersion.value).map((callable) => callable.action)
    : [],
);
const currentCallable = computed(() =>
  selectedItem.value
    ? packageCallables(selectedItem.value, selectedVersion.value).find(
        (callable) => callable.action.function_name === selectedExport.value,
      )
    : null,
);
const currentAction = computed(() =>
  actions.value.find((action) => action.function_name === selectedExport.value),
);
const currentProvider = computed(() =>
  selectedItem.value ? packageVersionProvider(selectedItem.value, selectedVersion.value) : null,
);
const preparations = computed(() =>
  packages.preparations.filter(
    (record) =>
      record.observation.binding.version_id === currentVersion.value?.id &&
      (!selectedExport.value || record.observation.binding.export_name === selectedExport.value),
  ),
);
const aliasError = computed(() =>
  /^[A-Za-z][A-Za-z0-9_-]*$/.test(promoteAlias.value)
    ? ""
    : "Alias must start with a letter and use letters, numbers, underscores, or hyphens.",
);

let selectionRevision = 0;

async function selectItem(item: PackageCatalogItem) {
  const revision = ++selectionRevision;
  selectedId.value = item.id;
  detailTab.value = "api";
  selectedExport.value = "";
  selectedVersion.value = null;
  await packages.selectPackage(item.package);
  return revision === selectionRevision && selectedId.value === item.id;
}

async function selectCallable(item: PackageCatalogItem, callable: PackageCallable) {
  if (!(await selectItem(item))) {
    return;
  }

  if (item.package && callable.version !== null) {
    inspectRelease(callable.version, callable.action.function_name);
    return;
  }

  selectedExport.value = callable.action.function_name;
}

function inspectRelease(version: number, name = "") {
  if (!versions.value.some((release) => release.version === version)) {
    return;
  }

  selectedVersion.value = version;
  selectedExport.value = name;
  detailTab.value = "api";
}

function clearSelection() {
  selectionRevision += 1;
  selectedId.value = "";
  void packages.selectPackage(null);
}

function editSource() {
  if (canManage.value && selectedItem.value?.package && currentVersion.value) {
    editingSource.value = { pkg: selectedItem.value.package, version: currentVersion.value };
  }
}

async function sourcePublished(version: PackageVersion) {
  await refresh();

  if (packages.selectedPackage?.id === version.package_id) {
    inspectRelease(version.version);
  }
}

let refreshRevision = 0;

async function refresh() {
  const revision = ++refreshRevision;
  refreshing.value = true;

  try {
    await Promise.all([packages.refreshPackages(), providers.fetchProviders()]);
    applyFocus();
  } finally {
    if (revision === refreshRevision) {
      refreshing.value = false;
    }
  }
}

function applyFocus() {
  if (!providers.focusedProvider) {
    return;
  }

  const focus = resolvePackageFocus(
    allItems.value,
    providers.focusedProvider,
    providers.focusedAction,
  );

  if (!focus) {
    return;
  }

  providers.focusProviderAction("");

  if (focus.callable) {
    void selectCallable(focus.item, focus.callable);
    return;
  }

  void selectItem(focus.item);
}

watch(
  () => packages.selectedPackage,
  (pkg) => {
    if (!pkg) {
      return;
    }

    const samePackage = selectedId.value === pkg.id;
    selectedId.value = pkg.id;

    if (
      !samePackage ||
      !pkg.versions?.some((version) => version.version === selectedVersion.value)
    ) {
      const item = allItems.value.find((item) => item.id === pkg.id);
      selectedVersion.value = item
        ? (preferredPackageVersion(item) ?? versions.value.at(0)?.version ?? null)
        : null;
    }
  },
);
watch(actions, (list) => {
  if (!list.some((action) => action.function_name === selectedExport.value)) {
    selectedExport.value = "";
  }
});
watch(() => [providers.focusedProvider, providers.focusedAction], applyFocus);
watch(allItems, applyFocus);
watch(matches, (list) => {
  if (
    !app.normalizedSearch ||
    !list.length ||
    list.some((match) => match.item.id === selectedId.value)
  ) {
    return;
  }

  const match = list[0];

  if (match.callables[0]) {
    void selectCallable(match.item, match.callables[0]);
    return;
  }

  void selectItem(match.item);
});
watch(
  () => [orgs.activeOrgId, app.serviceUrl],
  () => {
    editingSource.value = null;
    publishing.value = false;
    void refresh();
  },
);

async function promote() {
  if (selectedVersion.value !== null && !aliasError.value) {
    await packages.promote(promoteAlias.value, selectedVersion.value);
  }
}

let pollTimer: ReturnType<typeof window.setTimeout> | null = null;
let pollGeneration = 0;

function stopPolling() {
  pollGeneration += 1;

  if (pollTimer !== null) {
    window.clearTimeout(pollTimer);
  }

  pollTimer = null;
}

async function startPolling() {
  stopPolling();

  if (
    detailTab.value !== "runtime" ||
    !preparationVisible.value ||
    !packages.selectedPackage ||
    document.hidden ||
    !app.backendReachable
  ) {
    return;
  }

  const generation = pollGeneration;

  async function poll() {
    await packages.refreshPreparations();

    if (generation !== pollGeneration) {
      return;
    }

    pollTimer = window.setTimeout(poll, 5000);
  }

  await poll();
}

watch(
  () => [
    detailTab.value,
    preparationVisible.value,
    packages.selectedPackage?.id,
    app.backendReachable,
  ],
  startPolling,
);

function onVisibilityChange() {
  void startPolling();
}

onMounted(() => {
  document.addEventListener("visibilitychange", onVisibilityChange);
  void refresh();
});
onBeforeUnmount(() => {
  stopPolling();
  document.removeEventListener("visibilitychange", onVisibilityChange);
});
</script>

<style scoped>
.package-documentation {
  overflow-y: scroll;
  overflow-x: hidden;
  scrollbar-gutter: stable;
  scrollbar-width: auto;
}
.package-documentation > * {
  flex-shrink: 0;
}
.package-documentation::-webkit-scrollbar {
  width: 12px;
}
.package-documentation::-webkit-scrollbar-thumb {
  background: var(--color-fg-muted);
  border: 3px solid var(--color-surface);
  border-radius: 0;
}

.api-shell {
  container-type: inline-size;
}
.api-layout {
  display: grid;
  gap: 1.5rem;
}
.api-index {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.25rem 0.75rem;
  border-bottom: 1px solid var(--color-border);
  padding-bottom: 0.75rem;
}
.api-index-link {
  cursor: pointer;
  border: 0;
  background: transparent;
  padding: 0.25rem 0;
  font-size: var(--text-label);
  color: var(--color-fg-subtle);
  text-align: left;
  overflow-wrap: anywhere;
}
.api-index-link:hover,
.api-index-link[aria-current="page"] {
  color: var(--color-accent-text);
}
.api-index-link[aria-current="page"] {
  font-weight: var(--weight-semibold);
}
@container (min-width: 560px) {
  .api-layout {
    grid-template-columns: 140px minmax(0, 1fr);
  }
  .api-index {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    align-self: start;
    border-bottom: 0;
    border-right: 1px solid var(--color-border);
    padding: 0 1rem 0 0;
  }
}
</style>
