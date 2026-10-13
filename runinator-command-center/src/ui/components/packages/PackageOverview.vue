<template>
  <section class="grid gap-3" aria-label="Package contract overview">
    <div class="flex flex-wrap gap-1.5">
      <span v-if="provider.metadata.contract" class="badge bg-surface-muted text-fg-subtle"
        >{{ provider.metadata.contract }} contract</span
      >
      <span v-for="scope in scopes" :key="scope" class="badge bg-surface-muted text-fg-subtle"
        ><Icon name="key" :size="11" />{{ scope }}</span
      >
      <span v-if="!scopes.length" class="text-xs text-fg-muted"
        >No credential scopes declared.</span
      >
      <span
        v-if="
          provider.metadata.execution_profile &&
          provider.metadata.execution_profile !== 'unsupported'
        "
        class="badge bg-info-bg text-info-fg"
        >Execution profile · {{ provider.metadata.execution_profile }}</span
      >
    </div>
    <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
      <MetricCard label="Callables" :value="summary.actions" />
      <MetricCard label="Inputs" :value="summary.parameters" />
      <MetricCard label="Outputs" :value="summary.results" />
      <MetricCard label="Credential scopes" :value="summary.credentialScopes" />
    </div>
    <p v-if="!provider.actions.length" class="hint m-0">This contract declares no callables.</p>
    <div v-else class="grid gap-2 sm:grid-cols-2">
      <button
        v-for="action in provider.actions"
        :key="action.function_name"
        type="button"
        class="grid gap-2 rounded-md border border-border-subtle bg-surface-subtle p-3 text-left hover:border-accent hover:bg-surface"
        @click="emit('select', action.function_name)"
      >
        <span class="flex min-w-0 items-center gap-2"
          ><code class="min-w-0 flex-1 break-words font-semibold">{{ action.function_name }}</code
          ><Icon name="chevron-right" :size="14"
        /></span>
        <span class="text-xs leading-relaxed text-fg-subtle">{{
          action.description || "No description provided."
        }}</span>
        <span class="text-xs text-fg-muted"
          >{{ action.parameters.length }} inputs · {{ action.results.length }} outputs ·
          {{ action.pure ? "Pure" : "Effect" }}</span
        >
      </button>
    </div>
  </section>
</template>
<script setup lang="ts">
import { computed } from "vue";
import type { ProviderMetadata } from "../../../core/domain/models";
import { summarizeProviderCatalog } from "../../../core/utils/provider-catalog";
import Icon from "../shared/Icon.vue";
import MetricCard from "../shared/MetricCard.vue";
const props = defineProps<{ provider: ProviderMetadata }>();
const emit = defineEmits<{ select: [name: string] }>();
const summary = computed(() => summarizeProviderCatalog([props.provider]));
const scopes = computed(() =>
  [
    ...new Set([
      ...props.provider.metadata.credential_scopes,
      ...props.provider.actions.flatMap((action) => action.credential_scopes),
    ]),
  ].sort(),
);
</script>
