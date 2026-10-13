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
        <div class="panel flex min-h-0 flex-col">
          <PanelHeader
            title="Packages"
            icon="box"
            eyebrow="Callable catalog"
            description="Browse provider actions and function exports together. Inspect contracts, runtime setup, versions, and worker preparation. Edit source with files and runinatorctl, then publish an archive."
          >
            <div class="btn-row">
              <button class="btn" :disabled="refreshing" @click="refresh">
                <Icon name="refresh" /><span>Refresh</span>
              </button>
              <button class="btn btn-primary" :disabled="!canManage" @click="publishing = true">
                <Icon name="upload" /><span>Publish</span>
              </button>
            </div>
          </PanelHeader>
          <p v-if="packages.refreshError || providers.error" class="error m-0 text-xs" role="alert">
            {{ packages.refreshError || providers.error }}
            <button class="btn btn-sm" @click="refresh">Retry</button>
          </p>
          <div class="flex flex-wrap gap-2">
            <label class="grid gap-1 text-xs text-fg-muted"
              >Show<select v-model="kind" aria-label="Catalog filter">
                <option value="all">All callables</option>
                <option value="packages">Published packages</option>
                <option value="runtime">Runtime contracts</option>
              </select></label
            >
            <span class="badge self-end bg-surface-muted text-fg-muted"
              >{{ items.length }} entries</span
            >
          </div>
          <LoadingPanel
            v-if="refreshing && !items.length"
            compact
            message="Loading callable catalog…"
          />
          <EmptyState
            v-else-if="!items.length"
            compact
            icon="search"
            title="No matching packages"
            description="Refresh the catalog or change your search."
          />
          <div class="flex min-h-0 flex-1 flex-col gap-1 overflow-auto">
            <button
              v-for="item in items"
              :key="item.id"
              class="flex w-full min-w-0 flex-col gap-1 rounded-md border px-3 py-2 text-left hover:bg-surface-hover"
              :class="
                selectedItem?.id === item.id
                  ? 'border-accent bg-accent-soft'
                  : 'border-border-subtle bg-surface'
              "
              :aria-current="selectedItem?.id === item.id ? 'true' : undefined"
              @click="selectItem(item)"
            >
              <span class="block w-full truncate font-mono text-[13px] font-semibold">{{
                item.title
              }}</span>
              <span class="block w-full truncate text-[11px] text-fg-muted">{{
                item.package ? qualifiedPackageName(item.package) : "Runtime contract · read only"
              }}</span>
              <span
                v-if="item.package?.description"
                class="block w-full truncate text-xs text-fg-muted"
                >{{ item.package.description }}</span
              >
            </button>
          </div>
        </div>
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
            </template>
            <section class="grid gap-2" aria-label="Callable exports">
              <h3 class="m-0 text-sm font-semibold">
                {{ selectedItem.package ? "Exports" : "Runtime callables" }}
              </h3>
              <div class="flex flex-wrap gap-1">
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
              <p v-if="!actions.length" class="hint m-0">No exports available for this version.</p>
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
  </section>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { PackageCatalogItem } from "../../core/utils/package-catalog";
import { exportContract, unifiedPackageCatalog } from "../../core/utils/package-catalog";
import { qualifiedPackageName } from "../../core/domain/models";
import { usePackagesStore } from "../adapters/pinia/packages";
import { useOrgsStore } from "../adapters/pinia/orgs";
import { useProvidersStore } from "../adapters/pinia/providers";
import { useAppStore } from "../adapters/pinia/app";
import { useCan } from "../composables/useCan";
import DataTable from "../components/shared/DataTable.vue";
import EmptyState from "../components/shared/EmptyState.vue";
import Icon from "../components/shared/Icon.vue";
import LoadingPanel from "../components/shared/LoadingPanel.vue";
import PanelHeader from "../components/shared/PanelHeader.vue";
import MobileBackBar from "../components/shared/MobileBackBar.vue";
import SplitPane from "../components/shared/SplitPane.vue";
import PublishPackageDialog from "../components/packages/PublishPackageDialog.vue";
import PackageRuntimeDetails from "../components/packages/PackageRuntimeDetails.vue";
import PackagePreparationDetails from "../components/packages/PackagePreparationDetails.vue";
import PackageContractDetail from "../components/packages/PackageContractDetail.vue";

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
const refreshing = ref(false);
const preparationVisible = ref(true);
const promoteAlias = ref("production");
const allItems = computed(() =>
  unifiedPackageCatalog(packages.packages, packages.catalog, providers.providers),
);
const items = computed(() =>
  unifiedPackageCatalog(
    packages.packages,
    packages.catalog,
    providers.providers,
    app.normalizedSearch,
  ).filter(
    (item) => kind.value === "all" || (kind.value === "packages" ? !!item.package : !item.package),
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
const exports = computed(
  () =>
    selectedItem.value?.exports.filter((entry) => entry.version === selectedVersion.value) ?? [],
);
const actions = computed(() =>
  selectedItem.value?.package
    ? exports.value.map(exportContract)
    : (selectedItem.value?.provider?.actions ?? []),
);
const currentAction = computed(() =>
  actions.value.find((action) => action.function_name === selectedExport.value),
);
const currentProvider = computed(() => {
  const item = selectedItem.value;

  if (!item) {
    return null;
  }

  if (!item.package) {
    return item.provider;
  }

  const entry = exports.value.find((entry) => entry.export_name === selectedExport.value);
  return (
    entry?.provider ?? {
      name: `packages.${qualifiedPackageName(item.package)}`,
      actions: actions.value,
      metadata: { credential_scopes: [] },
    }
  );
});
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

async function selectItem(item: PackageCatalogItem) {
  selectedId.value = item.id;
  selectedExport.value = "";
  selectedVersion.value = null;
  await packages.selectPackage(item.package);
}

function clearSelection() {
  selectedId.value = "";
  void packages.selectPackage(null);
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

  const name = providers.focusedProvider;
  const action = providers.focusedAction;
  const item = allItems.value.find(
    (item) =>
      item.title === name ||
      item.exports.some(
        (entry) =>
          entry.provider?.name === name ||
          `packages.${entry.namespace ? `${entry.namespace}.` : ""}${entry.package_name}` === name,
      ),
  );

  if (!item) {
    return;
  }

  providers.focusProviderAction("");
  void selectItem(item).then(() => {
    if (selectedId.value === item.id) {
      selectedExport.value = action;
    }
  });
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
      selectedVersion.value = pkg.latest_version ?? versions.value.at(0)?.version ?? null;
    }
  },
);
watch(actions, (list) => {
  if (!list.some((action) => action.function_name === selectedExport.value)) {
    selectedExport.value = list[0]?.function_name ?? "";
  }
});
watch(() => [providers.focusedProvider, providers.focusedAction], applyFocus);
watch(allItems, applyFocus);
watch(
  () => [orgs.activeOrgId, app.serviceUrl],
  () => {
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
