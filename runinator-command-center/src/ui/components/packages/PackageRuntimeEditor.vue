<template>
  <section class="grid gap-3" aria-label="Edit runtime setup">
    <div class="grid gap-3 sm:grid-cols-2">
      <label class="grid gap-1 text-xs text-fg-muted"
        >Runtime
        <input
          :value="modelValue.runtime"
          :disabled="disabled"
          placeholder="python3.14.7"
          @input="update({ runtime: ($event.target as HTMLInputElement).value })"
        />
      </label>
      <label class="grid gap-1 text-xs text-fg-muted"
        >Execution
        <select
          aria-label="Execution"
          :value="modelValue.execution ?? 'container'"
          :disabled="disabled"
          @change="
            update({
              execution: ($event.target as HTMLSelectElement).value as 'host' | 'container',
            })
          "
        >
          <option value="container">Container</option>
          <option value="host">Host</option>
        </select>
      </label>
    </div>
    <label class="flex items-center gap-2 text-xs text-fg-muted">
      <input
        type="checkbox"
        :checked="modelValue.sdk != null"
        :disabled="disabled"
        @change="
          update({ sdk: ($event.target as HTMLInputElement).checked ? { version: '1.0.0' } : null })
        "
      />
      Use typed package SDK
    </label>
    <label v-if="modelValue.sdk" class="grid gap-1 text-xs text-fg-muted">
      SDK version
      <input
        :value="modelValue.sdk.version"
        :disabled="disabled"
        placeholder="1.0.0"
        @input="update({ sdk: { version: ($event.target as HTMLInputElement).value } })"
      />
    </label>
    <p v-if="containerRequired" class="hint m-0" role="status">
      Enterprise runs preparation and invocation in containers. A declared host preference is
      preserved for Personal and Team installations.
    </p>
    <label
      v-if="containerRequired || modelValue.execution !== 'host'"
      class="grid gap-1 text-xs text-fg-muted"
      >Container image
      <input
        :value="modelValue.image ?? ''"
        :disabled="disabled"
        placeholder="Use the managed image for this runtime"
        @input="update({ image: ($event.target as HTMLInputElement).value || null })"
      />
    </label>
    <p class="hint m-0">
      Dependency and build files travel with the source. Preparation commands install dependencies
      or compile code before invocation.
    </p>
    <div class="grid gap-2">
      <h3 class="m-0 text-sm font-semibold">Preparation commands</h3>
      <p v-if="!modelValue.prepare?.length" class="hint m-0">
        Uses the runtime's managed preparation.
      </p>
      <PackageCommandEditor
        v-for="(command, index) in modelValue.prepare ?? []"
        :key="index"
        :model-value="command"
        :label="'Preparation ' + String(index + 1)"
        :disabled="disabled"
        @update:model-value="setPreparation(index, $event)"
        @remove="update({ prepare: modelValue.prepare?.filter((_, at) => at !== index) })"
      />
      <Button
        class="justify-self-start"
        size="sm"
        :disabled="disabled"
        @click="update({ prepare: [...(modelValue.prepare ?? []), ['']] })"
        >Add preparation command</Button
      >
    </div>
    <div class="grid gap-2">
      <h3 class="m-0 text-sm font-semibold">Invocation command</h3>
      <PackageCommandEditor
        v-if="modelValue.command?.length"
        :model-value="modelValue.command"
        label="Invocation"
        :disabled="disabled"
        @update:model-value="update({ command: $event })"
        @remove="update({ command: [] })"
      />
      <template v-else>
        <p class="hint m-0">Uses the runtime's managed invocation adapter.</p>
        <Button
          class="justify-self-start"
          size="sm"
          :disabled="disabled"
          @click="update({ command: [''] })"
          >Set custom invocation command</Button
        >
      </template>
    </div>
    <p class="hint m-0">
      Each field is one command argument. Use <code>{package}</code>, <code>{environment}</code>,
      <code>{handler}</code>, <code>{python}</code>, or <code>{cargo}</code> where needed.
      Preparation runs on the worker when this version is first used.
    </p>
  </section>
</template>
<script setup lang="ts">
import type { PackageRuntimeSpec } from "../../../core/domain/models";
import { computed } from "vue";
import { useAuthStore } from "../../adapters/pinia/auth";
import Button from "../shared/Button.vue";
import PackageCommandEditor from "./PackageCommandEditor.vue";
const auth = useAuthStore();
const containerRequired = computed(
  () =>
    auth.operatingProfile === "distributed" ||
    auth.systemProfile?.execution_policy === "container_only",
);
const props = defineProps<{ modelValue: PackageRuntimeSpec; disabled?: boolean }>();
const emit = defineEmits<{ "update:modelValue": [runtime: PackageRuntimeSpec] }>();

function update(patch: Partial<PackageRuntimeSpec>) {
  emit("update:modelValue", { ...props.modelValue, ...patch });
}

function setPreparation(index: number, command: string[]) {
  update({
    prepare: props.modelValue.prepare?.map((current, at) => (at === index ? command : current)),
  });
}
</script>
