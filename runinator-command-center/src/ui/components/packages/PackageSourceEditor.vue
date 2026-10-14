<template>
  <Modal
    :title="'Edit ' + qualifiedPackageName(pkg)"
    width="min(1120px, calc(100vw - 24px))"
    :close-on-backdrop="false"
    :close-on-esc="false"
    @close="close"
  >
    <p class="hint m-0">
      Draft from v{{ version.version }}. Publish a new immutable version when ready. Existing
      versions and compiled workflows retain their source.
    </p>
    <LoadingPanel v-if="state.loading" compact message="Loading published source…" />
    <p v-if="state.error" class="error m-0 text-xs" role="alert">
      {{ state.error
      }}<Button v-if="!draft && !state.loading" size="sm" @click="source.open(pkg, version)"
        >Retry</Button
      >
    </p>
    <template v-if="draft">
      <nav class="flex flex-wrap gap-1" aria-label="Package source sections">
        <Button
          v-for="section in sections"
          :key="section.value"
          size="sm"
          :variant="tab === section.value ? 'primary' : 'default'"
          :class="{ selected: tab === section.value }"
          :aria-pressed="tab === section.value"
          @click="tab = section.value"
          >{{ section.label }}</Button
        >
      </nav>
      <fieldset class="m-0 min-w-0 border-0 p-0" :disabled="state.publishing || !canManage">
        <section
          v-if="tab === 'source' || tab === 'dependencies'"
          class="grid gap-3 md:grid-cols-[240px_minmax(0,1fr)]"
        >
          <div class="grid content-start gap-2">
            <div class="flex items-center gap-2">
              <h3 class="m-0 flex-1 text-sm">
                {{ tab === "dependencies" ? "Dependency files" : "Source files" }}
              </h3>
              <span class="badge bg-surface-muted">{{ visibleFiles.length }}</span>
            </div>
            <p v-if="tab === 'dependencies'" class="hint m-0">
              Edit dependency declarations and lockfiles. Use Runtime setup to configure
              installation and build commands.
            </p>
            <div class="grid max-h-64 gap-1 overflow-auto md:max-h-96" aria-label="Package files">
              <button
                v-for="file in visibleFiles"
                :key="file.name"
                type="button"
                class="min-w-0 rounded-md border px-2 py-1.5 text-left text-xs hover:border-accent"
                :class="
                  selectedName === file.name
                    ? 'border-accent bg-accent-soft'
                    : 'border-border-subtle bg-surface-subtle'
                "
                :aria-current="selectedName === file.name ? 'true' : undefined"
                @click="selectedName = file.name"
              >
                <span class="block break-all font-mono">{{ file.name }}</span
                ><span class="text-fg-muted"
                  >{{ file.text === null ? "Binary · " : ""
                  }}{{ formatFileSize(file.content.byteLength)
                  }}{{ changedNames.has(file.name) ? " · Edited" : "" }}</span
                >
              </button>
            </div>
            <p v-if="!visibleFiles.length" class="hint m-0">
              No {{ tab === "dependencies" ? "dependency" : "source" }} files.
            </p>
            <form class="grid gap-1" @submit.prevent="addFile">
              <label class="grid gap-1 text-xs text-fg-muted"
                >New file path<input
                  v-model="newPath"
                  placeholder="requirements.lock or src/actions.py"
              /></label>
              <Button size="sm" type="submit" :disabled="!newPath.trim()">Add file</Button>
            </form>
            <label class="grid gap-1 text-xs text-fg-muted"
              >Upload directory
              <input v-model.trim="uploadDirectory" placeholder="Package root" />
            </label>
            <label class="grid gap-1 text-xs text-fg-muted"
              >Upload or replace files<input
                type="file"
                multiple
                aria-label="Upload package files"
                @change="uploadFiles"
            /></label>
          </div>
          <div class="grid min-w-0 content-start gap-2">
            <template v-if="selectedFile">
              <div class="flex flex-wrap items-end gap-2">
                <label class="grid min-w-0 flex-1 gap-1 text-xs text-fg-muted"
                  >File path<input v-model="renamePath" class="w-full font-mono"
                /></label>
                <Button
                  size="sm"
                  :disabled="managedSdk || renamePath === selectedName || !renamePath.trim()"
                  @click="renameFile"
                  >Rename</Button
                >
                <Button size="sm" variant="danger" :disabled="managedSdk" @click="removeFile"
                  >Remove</Button
                >
              </div>
              <p v-if="managedSdk" class="hint m-0">
                The language SDK is managed by Runinator and refreshed when publishing.
              </p>
              <CodeEditor
                v-if="selectedFile.text !== null"
                :key="selectedFile.name"
                v-model="selectedText"
                :title="selectedFile.name"
                :language="packageFileLanguage(selectedFile.name)"
                :readonly="state.publishing || !canManage || managedSdk"
              />
              <p v-else class="hint">
                This binary asset is retained byte-for-byte. Upload a replacement with the same
                filename to change it.
              </p>
            </template>
            <EmptyState
              v-else
              compact
              icon="file"
              title="Choose a file"
              description="Select or add a file to edit this draft."
            />
          </div>
        </section>
        <PackageRuntimeEditor
          v-else-if="tab === 'runtime' && runtime"
          :model-value="runtime"
          :disabled="state.publishing || !canManage"
          @update:model-value="source.setRuntime"
        />
        <p v-else-if="tab === 'runtime'" class="error text-xs">{{ runtimeIssue }}</p>
        <section v-else-if="tab === 'manifest'" class="grid gap-2">
          <p class="hint m-0">
            Schemas regenerate from Python/Rust types or @runinator source contracts when
            publishing. Advanced: edit provider authentication, resource limits, and other manifest
            metadata. Keep this package's name and namespace. Provider action schemas must match
            their exports.
          </p>
          <CodeEditor
            v-model="manifestText"
            language="json"
            :title="MANIFEST_FILE"
            :readonly="state.publishing || !canManage"
          />
        </section>
        <section v-else class="grid gap-3" aria-label="Review package release">
          <dl class="m-0 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1 text-xs">
            <dt>Package</dt>
            <dd class="m-0 break-all font-mono">{{ qualifiedPackageName(pkg) }}</dd>
            <dt>Based on</dt>
            <dd class="m-0">v{{ version.version }} · {{ shortDigest(version.artifact_digest) }}</dd>
            <template v-if="manifest"
              ><dt>Runtime</dt>
              <dd class="m-0">
                {{ manifest.runtime.runtime }} · {{ manifest.runtime.execution ?? "container" }}
              </dd>
              <dt>Exports</dt>
              <dd class="m-0">
                {{ manifest.exports.map((entry) => entry.name).join(", ") }}
              </dd></template
            >
            <dt>Files</dt>
            <dd class="m-0">{{ draft.files.length }} · {{ changes.length }} changed</dd>
          </dl>
          <ul v-if="changes.length" class="m-0 grid gap-1 pl-5 text-xs">
            <li v-for="change in changes" :key="change.name">
              <span class="font-mono break-all">{{ change.name }}</span> · {{ change.kind }}
            </li>
          </ul>
          <p v-else class="hint m-0">No source or setup changes yet.</p>
          <label class="grid gap-1 text-xs text-fg-muted"
            >Alias promotion<select v-model="promotion" aria-label="Alias promotion">
              <option value="none">Keep current aliases</option>
              <option value="alias">Move an alias to this new version</option>
            </select></label
          >
          <label v-if="promotion === 'alias'" class="grid gap-1 text-xs text-fg-muted"
            >Alias name<input v-model.trim="alias" maxlength="64" placeholder="latest"
          /></label>
          <p class="hint m-0">
            API schemas regenerate from source when publishing. Publishing stores this source
            release. Workers prepare dependencies and compiled code when it is used. Moving an alias
            affects future compilation; existing workflows retain their pinned versions.
          </p>
        </section>
      </fieldset>
      <p v-if="validationIssue" class="error m-0 text-xs" role="alert">{{ validationIssue }}</p>
      <p v-if="aliasIssue && tab === 'review'" class="error m-0 text-xs" role="alert">
        {{ aliasIssue }}
      </p>
    </template>
    <template #actions>
      <Button variant="ghost" :disabled="state.publishing" @click="close">{{
        changes.length ? "Discard draft" : "Close"
      }}</Button>
      <Button v-if="draft && tab !== 'review'" variant="primary" @click="tab = 'review'"
        >Review changes</Button
      >
      <Button
        v-else-if="draft"
        variant="primary"
        :loading="state.publishing"
        :disabled="!canPublish"
        @click="publish"
        >Publish new version</Button
      >
    </template>
  </Modal>
</template>
<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { CodePackage, PackageVersion } from "../../../core/domain/models";
import {
  MANIFEST_FILE,
  qualifiedPackageName,
  shortDigest,
  validatePackageAlias,
} from "../../../core/domain/models";
import { createPackageSourceService } from "../../../core/services/package-source";
import {
  isDependencyFile,
  packageFileLanguage,
  packageSourceChanges,
  sourceManifest,
  sourceRuntime,
} from "../../../core/utils/package-source";
import { errorMessage, formatFileSize } from "../../../core/utils/format";
import { usePackagesStore } from "../../adapters/pinia/packages";
import { bindServiceState } from "../../adapters/pinia/sync";
import Button from "../shared/Button.vue";
import CodeEditor from "../shared/CodeEditor.vue";
import EmptyState from "../shared/EmptyState.vue";
import LoadingPanel from "../shared/LoadingPanel.vue";
import Modal from "../shared/Modal.vue";
import PackageRuntimeEditor from "./PackageRuntimeEditor.vue";
const props = defineProps<{ pkg: CodePackage; version: PackageVersion; canManage: boolean }>();
const emit = defineEmits<{ close: []; published: [version: PackageVersion] }>();
const packages = usePackagesStore();
const source = createPackageSourceService((request) => packages.publish(request));
const state = bindServiceState(source);
const draft = computed(() => state.value.draft);
const tab = ref("source");
const sections = [
  { value: "source", label: "Source" },
  { value: "dependencies", label: "Dependencies" },
  { value: "runtime", label: "Runtime setup" },
  { value: "manifest", label: "Advanced manifest" },
  { value: "review", label: "Review & publish" },
];
const selectedName = ref("");
const newPath = ref("");
const renamePath = ref("");
const uploadDirectory = ref("");
const promotion = ref("none");
const alias = ref("latest");
const files = computed(() =>
  [...(draft.value?.files ?? [])].sort((left, right) => left.name.localeCompare(right.name)),
);
const visibleFiles = computed(() =>
  files.value.filter(
    (file) =>
      file.name !== MANIFEST_FILE && isDependencyFile(file.name) === (tab.value === "dependencies"),
  ),
);
const selectedFile = computed(() =>
  visibleFiles.value.find((file) => file.name === selectedName.value),
);
const managedSdk = computed(() =>
  Boolean(
    (/^(python|py)(?:\d|$)/i.test(draft.value?.base.runtime.runtime.trim() ?? "") &&
      selectedFile.value?.name.startsWith("runinator_sdk/")) ||
    selectedFile.value?.name.startsWith(".runinator-sdk/"),
  ),
);
const selectedText = computed({
  get: () => selectedFile.value?.text ?? "",
  set: (text: string) => {
    if (selectedFile.value) {
      source.setText(selectedFile.value.name, text);
    }
  },
});
const manifestText = computed({
  get: () => draft.value?.files.find((file) => file.name === MANIFEST_FILE)?.text ?? "",
  set: (text: string) => {
    source.setText(MANIFEST_FILE, text);
  },
});
const changes = computed(() => (draft.value ? packageSourceChanges(draft.value) : []));
const changedNames = computed(() => new Set(changes.value.map((change) => change.name)));
const validation = computed(() => {
  if (!draft.value) {
    return { manifest: null, issue: "" };
  }

  try {
    return { manifest: sourceManifest(draft.value), issue: "" };
  } catch (cause) {
    return { manifest: null, issue: errorMessage(cause) };
  }
});
const manifest = computed(() => validation.value.manifest);
const validationIssue = computed(() => validation.value.issue);
const runtimeResult = computed(() => {
  if (!draft.value) {
    return { runtime: null, issue: "" };
  }

  try {
    return { runtime: sourceRuntime(draft.value), issue: "" };
  } catch (cause) {
    return { runtime: null, issue: errorMessage(cause) };
  }
});
const runtime = computed(() => runtimeResult.value.runtime);
const runtimeIssue = computed(() => runtimeResult.value.issue);
const aliasIssue = computed(() => {
  if (promotion.value !== "alias") {
    return "";
  }

  try {
    validatePackageAlias(alias.value);
    return "";
  } catch (cause) {
    return errorMessage(cause);
  }
});
const canPublish = computed(
  () =>
    props.canManage &&
    !!manifest.value &&
    changes.value.length > 0 &&
    !aliasIssue.value &&
    !state.value.loading &&
    !state.value.publishing,
);
watch(visibleFiles, (list) => {
  if (!list.some((file) => file.name === selectedName.value)) {
    selectedName.value =
      (
        list.find((file) => file.name === "actions.py") ??
        list.find((file) => file.text !== null) ??
        list.at(0)
      )?.name ?? "";
  }
});
watch(selectedName, (name) => {
  renamePath.value = name;
  uploadDirectory.value = name.split("/").slice(0, -1).join("/");
});

function addFile() {
  const name = newPath.value.trim();
  source.addFile(name);

  if (state.value.error) {
    return;
  }

  tab.value = isDependencyFile(name) ? "dependencies" : "source";
  selectedName.value = name;
  newPath.value = "";
}

function renameFile() {
  const name = renamePath.value.trim();
  source.renameFile(selectedName.value, name);

  if (state.value.error) {
    return;
  }

  tab.value = isDependencyFile(name) ? "dependencies" : "source";
  selectedName.value = name;
}

function removeFile() {
  if (window.confirm('Remove "' + selectedName.value + '" from this draft?')) {
    source.removeFile(selectedName.value);
  }
}

async function uploadFiles(event: Event) {
  const input = event.target as HTMLInputElement;

  try {
    const uploaded = await Promise.all(
      Array.from(input.files ?? []).map(async (file) => ({
        name: uploadDirectory.value ? uploadDirectory.value + "/" + file.name : file.name,
        content: new Uint8Array(await file.arrayBuffer()),
      })),
    );
    source.putFiles(uploaded);
  } catch (cause) {
    source.setError(errorMessage(cause));
  } finally {
    input.value = "";
  }
}

function close() {
  if (
    state.value.publishing ||
    (changes.value.length && !window.confirm("Discard this unpublished package draft?"))
  ) {
    return;
  }

  emit("close");
}

async function publish() {
  if (!canPublish.value) {
    return;
  }

  const version = await source.publish(promotion.value === "alias" ? alias.value : null);

  if (version) {
    emit("published", version);
    emit("close");
  }
}

onMounted(() => {
  void source.open(props.pkg, props.version);
});
onBeforeUnmount(() => {
  source.clear();
});
</script>
