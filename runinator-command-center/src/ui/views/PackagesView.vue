<template>
  <section class="pane h-full overflow-hidden">
    <SplitPane
      class="h-full w-full"
      storage-key="command-center.packages.split"
      :initial-first-pct="46"
      :min-first="360"
      :min-second="420"
      collapsible-second
      mobile-mode="toggle"
      :mobile-detail-active="!!packages.selectedPackage"
    >
      <template #first>
        <div class="panel">
          <PanelHeader
            title="Packages"
            icon="box"
            eyebrow="Package registry"
            description="A package export is immutable code published to the platform and called like any other action. Publish uploads a built archive and its manifest; runinatorctl packages publish &lt;path&gt; builds that archive from a working tree. Versions never change, and only aliases move."
          >
            <div class="btn-row">
              <button class="btn" :disabled="loading" @click="packages.refreshPackages">
                <LoadingSpinner v-if="loading" size="sm" label="Refreshing packages" />
                <Icon v-else name="refresh" />
                <span>Refresh</span>
              </button>
              <button class="btn btn-primary" :disabled="!canManage" @click="publishing = true">
                <Icon name="upload" />
                <span>Publish</span>
              </button>
              <button
                class="btn btn-danger"
                :disabled="!packages.selectedPackage || !canManage"
                @click="removeSelected"
              >
                <Icon name="trash" />
                <span>Delete</span>
              </button>
            </div>
          </PanelHeader>
          <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
            <MetricCard label="Visible packages" :value="packages.filteredPackages.length" />
            <MetricCard label="Versioned packages" :value="versionedPackageCount" />
            <MetricCard label="Selected aliases" :value="aliases.length" />
          </div>
          <DataTable table-class="entity-banner-table table-resize-disabled">
            <thead>
              <tr>
                <th>Package</th>
              </tr>
            </thead>
            <tbody>
              <tr v-if="loading && !packages.packages.length">
                <td class="px-3.5 py-3.5 text-center text-fg-muted">
                  <LoadingPanel compact :message="loadingMessage || 'Refreshing packages…'" />
                </td>
              </tr>
              <tr v-else-if="!packages.filteredPackages.length">
                <td class="!p-0 hover:!bg-transparent">
                  <EmptyState
                    class="packages-empty-state"
                    compact
                    :icon="packages.packages.length ? 'search' : 'box'"
                    :title="packages.packages.length ? 'No matches' : 'No packages published'"
                    :description="
                      packages.packages.length
                        ? `No packages match “${app.searchQuery}”.`
                        : 'Publish a package directory with `runinatorctl packages publish <path>` to call it from a workflow.'
                    "
                  />
                </td>
              </tr>
              <tr
                v-for="pkg in packages.filteredPackages"
                :key="pkg.id"
                class="cursor-pointer"
                :class="{ selected: packages.selectedPackage?.id === pkg.id }"
                @click="packages.selectPackage(pkg)"
              >
                <td :title="`${qualifiedPackageName(pkg)}\n${pkg.description ?? ''}`">
                  <div class="entity-banner-content">
                    <span class="entity-banner-title font-mono text-[12px]">
                      {{ qualifiedPackageName(pkg) }}
                    </span>
                    <span class="entity-banner-meta">
                      {{
                        pkg.latest_version ? `Latest v${String(pkg.latest_version)}` : "No version"
                      }}
                      <template v-if="pkg.description"> · {{ pkg.description }}</template>
                    </span>
                  </div>
                </td>
              </tr>
            </tbody>
          </DataTable>
        </div>
      </template>

      <template #second>
        <div class="panel details overflow-auto">
          <MobileBackBar @back="packages.selectPackage(null)" />
          <EmptyState
            v-if="!packages.selectedPackage"
            icon="box"
            title="No package selected"
            description="Pick a package to see its versions, aliases, and exports."
          />
          <template v-else>
            <h2 class="m-0 text-base font-semibold text-fg">
              {{ qualifiedPackageName(packages.selectedPackage) }}
            </h2>
            <p v-if="packages.selectedPackage.description" class="hint m-0">
              {{ packages.selectedPackage.description }}
            </p>

            <div class="mt-2 flex items-center gap-1">
              <h3 class="m-0 text-sm font-semibold text-fg">Aliases</h3>
              <HelpBubble
                text="An alias is the only mutable part of a published package. Moving one changes what new calls resolve to; an already-compiled workflow keeps calling the exact version it recorded."
                label="About function aliases"
              />
            </div>
            <DataTable>
              <thead>
                <tr>
                  <th>Alias</th>
                  <th>Version</th>
                  <th class="w-px"></th>
                </tr>
              </thead>
              <tbody>
                <tr v-if="!aliases.length">
                  <td colspan="3" class="px-3.5 py-2 text-fg-muted">
                    No aliases. Publishing moves <code>latest</code> unless the manifest opts out.
                  </td>
                </tr>
                <tr v-for="alias in aliases" :key="alias.id">
                  <td class="font-mono text-[12px]">{{ alias.name }}</td>
                  <td>{{ alias.version }}</td>
                  <td>
                    <button
                      class="btn btn-sm"
                      :disabled="!canManage"
                      @click="removeAlias(alias.name)"
                    >
                      <Icon name="trash" />
                    </button>
                  </td>
                </tr>
              </tbody>
            </DataTable>

            <form class="flex flex-wrap items-end gap-2" @submit.prevent="promote">
              <label class="grid gap-1 text-xs text-fg-muted">
                Alias
                <input
                  v-model.trim="promoteAlias"
                  required
                  maxlength="64"
                  pattern="[A-Za-z][A-Za-z0-9_-]*"
                  title="Start with a letter and use only letters, numbers, underscores, and hyphens."
                  placeholder="production"
                />
              </label>
              <label class="grid gap-1 text-xs text-fg-muted">
                Version
                <select v-model.number="promoteVersion">
                  <option v-for="version in versions" :key="version.id" :value="version.version">
                    {{ version.version }}
                  </option>
                </select>
              </label>
              <button class="btn btn-primary" type="submit" :disabled="!canPromote">
                <Icon name="approve" />
                <span>Move alias</span>
              </button>
            </form>
            <p v-if="aliasError" class="error m-0 text-xs" role="alert">{{ aliasError }}</p>

            <div class="mt-2 flex items-center gap-1">
              <h3 class="m-0 text-sm font-semibold text-fg">Exports</h3>
              <HelpBubble
                text="Call an export from a workflow with the dotted path below. A call resolves the promoted release at compile time and keeps its exact version and digest."
                label="About package exports"
              />
            </div>
            <DataTable>
              <thead>
                <tr>
                  <th>Call</th>
                  <th>Version</th>
                  <th>Aliases</th>
                  <th>Digest</th>
                </tr>
              </thead>
              <tbody>
                <tr v-if="!packages.selectedExports.length">
                  <td colspan="4" class="px-3.5 py-2 text-fg-muted">No exports published.</td>
                </tr>
                <tr v-for="entry in packages.selectedExports" :key="entry.export_id">
                  <td class="font-mono text-[12px]">{{ packageCallPath(entry) }}</td>
                  <td>{{ entry.version }}</td>
                  <td class="font-mono text-[11px]">{{ (entry.aliases ?? []).join(", ") }}</td>
                  <td class="font-mono text-[11px]" :title="entry.artifact_digest">
                    {{ shortDigest(entry.artifact_digest) }}
                  </td>
                </tr>
              </tbody>
            </DataTable>

            <h3 class="m-0 mt-2 text-sm font-semibold text-fg">Versions</h3>
            <DataTable>
              <thead>
                <tr>
                  <th>Version</th>
                  <th>Runtime</th>
                  <th>Execution</th>
                  <th>Preparation</th>
                  <th>Digest</th>
                  <th>Published</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="version in versions" :key="version.id">
                  <td>{{ version.version }}</td>
                  <td class="font-mono text-[12px]">{{ version.runtime?.runtime ?? "" }}</td>
                  <td>{{ version.runtime?.execution ?? "container" }}</td>
                  <td>
                    {{
                      version.runtime?.prepare?.length
                        ? `${version.runtime.prepare.length} steps on first use`
                        : "Managed runtime"
                    }}
                  </td>
                  <td class="font-mono text-[11px]" :title="version.artifact_digest">
                    {{ shortDigest(version.artifact_digest) }}
                  </td>
                  <td>{{ version.created_at }}</td>
                </tr>
              </tbody>
            </DataTable>
          </template>
        </div>
      </template>
    </SplitPane>
    <PublishPackageDialog v-if="publishing" @close="publishing = false" />
  </section>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import DataTable from "../components/shared/DataTable.vue";
import EmptyState from "../components/shared/EmptyState.vue";
import HelpBubble from "../components/shared/HelpBubble.vue";
import Icon from "../components/shared/Icon.vue";
import LoadingPanel from "../components/shared/LoadingPanel.vue";
import LoadingSpinner from "../components/shared/LoadingSpinner.vue";
import PanelHeader from "../components/shared/PanelHeader.vue";
import MobileBackBar from "../components/shared/MobileBackBar.vue";
import MetricCard from "../components/shared/MetricCard.vue";
import SplitPane from "../components/shared/SplitPane.vue";
import PublishPackageDialog from "../components/packages/PublishPackageDialog.vue";
import { usePackagesStore } from "../adapters/pinia/packages";
import { useOrgsStore } from "../adapters/pinia/orgs";
import { useAppStore } from "../adapters/pinia/app";
import { useOperationLoading } from "../composables/useOperationLoading";
import { useCan } from "../composables/useCan";
import { packageCallPath, qualifiedPackageName, shortDigest } from "../../core/domain/models";

const packages = usePackagesStore();
const orgs = useOrgsStore();
const app = useAppStore();
const { isLoading: loading, loadingMessage } = useOperationLoading("Refreshing packages");
// The backend enforces this. Disabling the controls only prevents the UI from offering an action that
// would be refused.
const { can } = useCan();
const canManage = computed(() => can("packages:manage"));

const publishing = ref(false);
const promoteAlias = ref("production");
const promoteVersion = ref<number | null>(null);

const aliases = computed(() => packages.selectedPackage?.aliases ?? []);
const versions = computed(() =>
  [...(packages.selectedPackage?.versions ?? [])].sort(
    (left, right) => right.version - left.version,
  ),
);
const versionedPackageCount = computed(
  () => packages.filteredPackages.filter((pkg) => pkg.latest_version != null).length,
);
const aliasError = computed(() => {
  const value = promoteAlias.value.trim();

  if (!value) {
    return "Alias is required.";
  }

  return /^[A-Za-z][A-Za-z0-9_-]*$/.test(value)
    ? ""
    : "Alias must start with a letter and contain only letters, numbers, underscores, and hyphens.";
});
const canPromote = computed(
  () => canManage.value && !aliasError.value && promoteVersion.value !== null,
);

async function removeSelected() {
  const selected = packages.selectedPackage;

  if (!selected || !window.confirm(`Delete code package “${qualifiedPackageName(selected)}”?`)) {
    return;
  }

  await packages.removeSelected();
}

async function removeAlias(name: string) {
  if (
    !window.confirm(`Remove alias “${name}”? Already compiled calls keep their pinned version.`)
  ) {
    return;
  }

  await packages.removeAlias(name);
}

// default the version picker to the newest, which is what a promotion almost always means.
watch(versions, (list) => {
  promoteVersion.value = list.at(0)?.version ?? null;
});

async function promote() {
  if (promoteVersion.value === null) {
    return;
  }

  await packages.promote(promoteAlias.value.trim(), promoteVersion.value);
}

async function refresh() {
  packages.clearPackages();
  await packages.refreshPackages();
}

onMounted(refresh);
watch(() => orgs.activeOrgId, refresh);
</script>
