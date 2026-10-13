<template>
  <section class="grid gap-5" aria-label="Package API overview">
    <p class="m-0 text-sm text-fg-subtle">
      {{ provider.actions.length }} callable{{ provider.actions.length === 1 ? "" : "s" }}. Select a
      function to read its signature, arguments, return values, and workflow usage.
    </p>
    <section aria-labelledby="package-functions">
      <h3 id="package-functions" class="mb-2 border-b border-border pb-2 text-base font-semibold">
        Functions
      </h3>
      <p v-if="!provider.actions.length" class="hint m-0">This contract declares no callables.</p>
      <ul v-else class="m-0 list-none divide-y divide-border-subtle p-0">
        <li v-for="action in provider.actions" :key="action.function_name" class="py-3">
          <button
            type="button"
            class="cursor-pointer border-0 bg-transparent p-0 text-left font-mono font-semibold text-accent-text hover:underline"
            @click="emit('select', action.function_name)"
          >
            {{ action.function_name }}
          </button>
          <span class="ml-3 text-[11px] text-fg-muted">{{ action.pure ? "pure" : "effect" }}</span>
          <p class="mt-1 mb-0 text-sm leading-relaxed text-fg-subtle">
            {{ action.description || "No description provided." }}
          </p>
        </li>
      </ul>
    </section>
    <section class="grid gap-2 border-t border-border pt-3" aria-label="Package contract">
      <h3 class="m-0 text-sm font-semibold">Package contract</h3>
      <p v-if="provider.metadata.contract" class="m-0 text-xs text-fg-subtle">
        {{ provider.metadata.contract }}
      </p>
      <p
        v-if="
          provider.metadata.execution_profile &&
          provider.metadata.execution_profile !== 'unsupported'
        "
        class="m-0 text-xs text-fg-subtle"
      >
        Execution profile: {{ provider.metadata.execution_profile }}
      </p>
      <p class="m-0 text-xs text-fg-muted">Credential scopes: {{ scopes.join(", ") || "none" }}</p>
    </section>
  </section>
</template>
<script setup lang="ts">
import { computed } from "vue";
import type { ProviderMetadata } from "../../../core/domain/models";
const props = defineProps<{ provider: ProviderMetadata }>();
const emit = defineEmits<{ select: [name: string] }>();
const scopes = computed(() =>
  [
    ...new Set([
      ...props.provider.metadata.credential_scopes,
      ...props.provider.actions.flatMap((action) => action.credential_scopes),
    ]),
  ].sort(),
);
</script>
