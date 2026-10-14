<template>
  <div class="grid gap-2 rounded-md border border-border-subtle bg-surface-subtle p-3 text-xs">
    <h3 class="m-0 text-sm font-semibold">Runtime and environment</h3>
    <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
      <dt>Language</dt>
      <dd class="m-0 font-mono">{{ version.runtime.runtime }}</dd>
      <dt>Requested execution</dt>
      <dd class="m-0">{{ version.runtime.execution ?? "container" }}</dd>
      <template v-if="containerRequired">
        <dt>Effective execution</dt>
        <dd class="m-0">Container · required by Enterprise policy</dd>
      </template>
      <template v-if="version.runtime.image"
        ><dt>Image</dt>
        <dd class="m-0 break-all font-mono">
          {{ version.runtime.image }}
        </dd></template
      >
      <dt>Digest</dt>
      <dd class="m-0 break-all font-mono">{{ version.artifact_digest }}</dd>
      <dt>Published</dt>
      <dd class="m-0">{{ version.created_at }}</dd>
    </dl>
    <p class="hint m-0">
      Dependencies are installed by preparation commands before an export runs.
    </p>
    <div v-if="version.runtime.command?.length">
      <strong>Invocation</strong
      ><code class="block break-all">{{ displayCommand(version.runtime.command) }}</code>
    </div>
    <ol v-if="version.runtime.prepare?.length" class="m-0 grid gap-1 pl-4">
      <li v-for="(command, index) in version.runtime.prepare" :key="index">
        <code class="break-all">{{ displayCommand(command) }}</code>
      </li>
    </ol>
    <p v-else class="hint m-0">
      Uses managed language preparation; no additional commands declared.
    </p>
  </div>
</template>
<script setup lang="ts">
import { computed } from "vue";
import { useAuthStore } from "../../adapters/pinia/auth";
import type { PackageVersion } from "../../../core/domain/models";
defineProps<{ version: PackageVersion }>();
const auth = useAuthStore();
const containerRequired = computed(
  () =>
    auth.operatingProfile === "distributed" ||
    auth.systemProfile?.execution_policy === "container_only",
);

function displayCommand(command: string[]) {
  return command
    .map((argument) => (/\s/.test(argument) ? JSON.stringify(argument) : argument))
    .join(" ");
}
</script>
