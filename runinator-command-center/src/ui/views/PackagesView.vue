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
        <div class="panel details overflow-auto">
          <MobileBackBar label="Back to packages" @back="clearSelection" />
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
              <button
                v-if="selectedItem.package"
                class="btn btn-primary"
                :disabled="!canManage || !currentVersion"
                @click="editSource"
              >
                <Icon name="edit" />Edit source
              </button>
              <button
                v-if="selectedItem.package"
                class="btn btn-danger"
                :disabled="!canManage || !packages.selectedPackage"
                @click="packages.removeSelected"
              >
                <Icon name="trash" />Archive
              </button>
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
            <template v-if="packages.selectedPackage && selectedItem.package">
              <label class="grid gap-1 text-xs text-fg-muted"
                >Version<select v-model.number="selectedVersion" aria-label="Version">
                  <option v-for="version in versions" :key="version.id" :value="version.version">
                    v{{ version.version
                    }}{{
                      version.version === packages.selectedPackage.latest_version
                        ? " · latest"
                        : ""
                    }}{{
                      aliases
                        .filter((alias) => alias.version === version.version)
                        .map((alias) => ` · ${alias.name}`)
                        .filter((name) => name !== " · latest")
                        .join("")
                    }}
                  </option>
                </select></label
              >
              <p v-if="!aliases.some((alias) => alias.name === 'latest')" class="hint m-0">
                No latest alias is promoted. Select a version to inspect its exports.
              </p>
              <PackageRuntimeDetails v-if="currentVersion" :version="currentVersion" />
              <details class="grid gap-2">
                <summary class="cursor-pointer text-sm font-semibold">
                  Aliases and promotion
                  <span class="badge bg-surface-muted text-fg-muted">{{ aliases.length }}</span>
                </summary>
                <p class="hint">
                  Moving an alias changes future resolution. Compiled workflows retain their pinned
                  versions.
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
            </template>
            <section
              v-if="!selectedItem.package || packages.selectedPackage"
              class="grid gap-2"
              aria-label="Callable exports"
            >
              <h3 class="m-0 text-sm font-semibold">
                {{ selectedItem.package ? "Exports" : "Runtime callables" }}
              </h3>
              <div v-if="selectedExport" class="flex flex-wrap gap-1">
                <button class="btn btn-sm" @click="selectedExport = ''">Overview</button>
                <button
                  v-for="action in actions"
                  :key="action.function_name"
                  class="btn btn-sm font-mono"
                  :class="{ selected: selectedExport === action.function_name }"
                  @click="selectedExport = action.function_name"
                >
                  {{ action.function_name }}
                </button>
              </div>
              <PackageOverview
                v-if="!selectedExport && currentProvider"
                :provider="currentProvider"
                @select="selectedExport = $event"
              />
              <template v-if="currentAction && currentProvider">
                <div v-if="canonicalReference" class="flex flex-wrap items-center gap-2 text-xs">
                  <code class="break-all">{{ canonicalReference }}</code
                  ><button class="btn btn-sm" @click="copyCanonical">Copy package reference</button>
                </div>
                <PackageContractDetail
                  :provider="currentProvider"
                  :action="currentAction"
                  @back="selectedExport = ''"
                />
              </template>
            </section>
            <section
              v-if="selectedItem.package && currentVersion"
              class="grid gap-2"
              aria-label="Worker preparation"
            >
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
const currentAction = computed(() =>
  actions.value.find((action) => action.function_name === selectedExport.value),
);
const currentProvider = computed(() =>
  selectedItem.value ? packageVersionProvider(selectedItem.value, selectedVersion.value) : null,
);
const canonicalReference = computed(() =>
  selectedItem.value?.package && selectedExport.value
    ? `packages.${qualifiedPackageName(selectedItem.value.package)}.${selectedExport.value}`
    : "",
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

async function copyCanonical() {
  try {
    await navigator.clipboard.writeText(canonicalReference.value);
  } catch {
    app.setError("Clipboard access is unavailable.");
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
  () => [preparationVisible.value, packages.selectedPackage?.id, app.backendReachable],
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
