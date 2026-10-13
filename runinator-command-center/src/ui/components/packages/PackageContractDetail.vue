<template>
  <div class="grid gap-3 [&_code]:font-mono [&_code]:text-[11px]">
    <template v-if="currentAction && currentProvider">
      <div class="flex flex-wrap items-center gap-1 text-xs text-fg-muted">
        <button
          type="button"
          class="cursor-pointer border-0 bg-transparent p-0 font-semibold text-accent-text hover:underline"
          @click="emit('back')"
        >
          {{ currentProvider.name }}
        </button>
        <Icon name="chevron-right" :size="12" />
        <span class="font-mono text-fg-subtle">{{ currentAction.function_name }}</span>
      </div>

      <div class="detail-header">
        <div class="min-w-0">
          <h2 class="m-0 break-words text-lg font-semibold text-fg">
            {{ currentAction.function_name }}
          </h2>
          <p
            v-if="currentAction.description"
            class="mt-1 mb-0 max-w-4xl text-[13px] text-fg-subtle"
          >
            {{ currentAction.description }}
          </p>
        </div>
        <button type="button" class="btn" @click="copyReference">
          <Icon :name="copiedReference ? 'check' : 'file'" />
          <span>{{ copiedReference ? "Copied" : "Copy reference" }}</span>
        </button>
      </div>

      <div class="flex flex-wrap gap-1.5" aria-label="Action metadata">
        <span
          v-if="
            currentProvider.metadata.execution_profile &&
            currentProvider.metadata.execution_profile !== 'unsupported'
          "
          class="badge bg-info-bg text-info-fg"
          >Execution profile · {{ currentProvider.metadata.execution_profile }}</span
        >
        <span
          class="badge"
          :class="currentAction.pure ? 'bg-info-bg text-info-fg' : 'bg-warning-bg text-warning-fg'"
        >
          <Icon :name="currentAction.pure ? 'bolt' : 'gear'" :size="11" />
          {{ currentAction.pure ? "Pure" : "Effect" }}
        </span>
        <span v-if="!currentAction.pure" class="badge bg-surface-muted text-fg-subtle">
          {{ deliveryLabel(currentAction.delivery_semantics) }}
        </span>
        <span
          v-if="currentProvider.metadata.contract"
          class="badge bg-surface-muted text-fg-subtle"
        >
          {{ currentProvider.metadata.contract }} contract
        </span>
        <span
          v-for="scope in [
            ...new Set([
              ...currentProvider.metadata.credential_scopes,
              ...currentAction.credential_scopes,
            ]),
          ]"
          :key="scope"
          class="badge bg-surface-muted text-fg-subtle"
        >
          <Icon name="key" :size="11" />{{ scope }}
        </span>
        <span v-if="currentAction.authentication" class="badge bg-info-bg text-info-fg">
          <Icon name="lock" :size="11" />{{ authenticationLabel(currentAction) }}
        </span>
      </div>

      <div class="grid grid-cols-[repeat(auto-fit,minmax(130px,1fr))] gap-2">
        <div class="metric-card">
          <span class="text-[11px] font-semibold uppercase tracking-wide text-fg-muted"
            >Inputs</span
          >
          <strong class="text-lg text-fg">{{ currentAction.parameters.length }}</strong>
        </div>
        <div class="metric-card">
          <span class="text-[11px] font-semibold uppercase tracking-wide text-fg-muted"
            >Required</span
          >
          <strong class="text-lg text-fg">{{ requiredParameterCount }}</strong>
        </div>
        <div class="metric-card">
          <span class="text-[11px] font-semibold uppercase tracking-wide text-fg-muted"
            >Outputs</span
          >
          <strong class="text-lg text-fg">{{ currentAction.results.length }}</strong>
        </div>
      </div>

      <section class="grid gap-2" aria-labelledby="provider-action-inputs">
        <div class="flex items-center justify-between gap-2">
          <h3 id="provider-action-inputs" class="text-[13px] font-semibold text-fg">Inputs</h3>
          <span class="text-xs text-fg-muted">{{ currentAction.parameters.length }}</span>
        </div>
        <div
          v-if="!currentAction.parameters.length"
          class="rounded-md border border-dashed border-border px-3 py-3 text-xs text-fg-muted"
        >
          This action takes no inputs.
        </div>
        <ul v-else class="m-0 grid list-none gap-2 p-0">
          <li
            v-for="param in currentAction.parameters"
            :key="param.name"
            class="rounded-md border border-border-subtle bg-surface-subtle p-3"
          >
            <div class="flex flex-wrap items-center gap-2">
              <code class="mr-auto font-semibold">{{ param.name }}</code>
              <span
                class="badge"
                :class="
                  param.required
                    ? 'bg-success-bg text-success-fg'
                    : 'bg-surface-muted text-fg-muted'
                "
              >
                {{ param.required ? "Required" : "Optional" }}
              </span>
              <span v-if="param.secret" class="badge bg-danger-bg text-danger-fg">
                <Icon name="lock" :size="11" />Secret
              </span>
              <span
                v-for="injection in param.credential_injections ?? []"
                :key="JSON.stringify(injection)"
                class="badge bg-info-bg text-info-fg"
              >
                {{ injection.kind }} injection
              </span>
            </div>
            <p
              v-if="param.description || param.label"
              class="mt-2 mb-0 text-xs leading-relaxed text-fg-subtle"
            >
              {{ param.description || param.label }}
            </p>
            <div class="mt-2 grid grid-cols-[repeat(auto-fit,minmax(180px,1fr))] gap-2 text-xs">
              <div class="min-w-0">
                <span class="block text-[10px] font-semibold uppercase tracking-wide text-fg-muted"
                  >Type</span
                >
                <code class="mt-0.5 block break-words whitespace-normal">{{
                  describeType(param.type)
                }}</code>
              </div>
              <div
                v-if="param.default_value !== undefined && param.default_value !== null"
                class="min-w-0"
              >
                <span class="block text-[10px] font-semibold uppercase tracking-wide text-fg-muted"
                  >Default</span
                >
                <code class="mt-0.5 block break-words whitespace-normal">{{
                  shortJson(param.default_value)
                }}</code>
              </div>
            </div>
          </li>
        </ul>
      </section>

      <p v-if="currentAction.open_results" class="hint">Additional output fields are allowed.</p>
      <section class="grid gap-2" aria-labelledby="provider-action-outputs">
        <div class="flex items-center justify-between gap-2">
          <h3 id="provider-action-outputs" class="text-[13px] font-semibold text-fg">Outputs</h3>
          <span class="text-xs text-fg-muted">{{ currentAction.results.length }}</span>
        </div>
        <div
          v-if="!currentAction.results.length"
          class="rounded-md border border-dashed border-border px-3 py-3 text-xs text-fg-muted"
        >
          This action declares no outputs.
        </div>
        <ul v-else class="m-0 grid list-none gap-2 p-0">
          <li
            v-for="result in currentAction.results"
            :key="result.name"
            class="rounded-md border border-border-subtle bg-surface-subtle p-3"
          >
            <code class="font-semibold">{{ result.name }}</code>
            <p
              v-if="result.description || result.label"
              class="mt-2 mb-0 text-xs leading-relaxed text-fg-subtle"
            >
              {{ result.description || result.label }}
            </p>
            <div class="mt-2 text-xs">
              <span class="block text-[10px] font-semibold uppercase tracking-wide text-fg-muted"
                >Type</span
              >
              <code class="mt-0.5 block break-words whitespace-normal">{{
                describeType(result.type)
              }}</code>
            </div>
          </li>
        </ul>
      </section>
    </template>
  </div>
</template>
<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import type {
  ActionMetadata,
  ProviderMetadata,
  DeliverySemantics,
  RuninatorType,
} from "../../../core/domain/models";
import { describeType as describeTypedValue } from "../../../core/utils/typed-value";
import Icon from "../shared/Icon.vue";
const props = defineProps<{ provider: ProviderMetadata; action: ActionMetadata }>();
const emit = defineEmits<{ back: [] }>();
const currentProvider = computed(() => props.provider);
const currentAction = computed(() => props.action);
const requiredParameterCount = computed(
  () => props.action.parameters.filter((parameter) => parameter.required).length,
);
const copiedReference = ref(false);
let copiedTimer: ReturnType<typeof window.setTimeout> | null = null;

async function copyReference() {
  try {
    await navigator.clipboard.writeText(`${props.provider.name}.${props.action.function_name}`);
    copiedReference.value = true;

    if (copiedTimer !== null) {
      window.clearTimeout(copiedTimer);
    }

    copiedTimer = window.setTimeout(() => {
      copiedReference.value = false;
      copiedTimer = null;
    }, 1800);
  } catch {
    /* embedded clipboard may be unavailable. */
  }
}

onBeforeUnmount(() => {
  if (copiedTimer !== null) {
    window.clearTimeout(copiedTimer);
  }
});

function authenticationLabel(action: ActionMetadata): string {
  if (!action.authentication) {
    return "No credentials required";
  }

  const modes = action.authentication.alternatives.map(
    (alternative) =>
      ({
        execution_profile: "execution profile",
        secrets: "secrets",
        local_machine: "local machine",
      })[alternative.kind],
  );
  return `${action.authentication.required ? "Requires" : "Supports"} ${modes.join(" or ")}${action.authentication.allow_multiple ? " (multiple allowed)" : ""}`;
}

function deliveryLabel(semantics: DeliverySemantics | undefined): string {
  return semantics === "idempotent"
    ? "Idempotent delivery"
    : semantics === "reconcilable"
      ? "Reconcilable delivery"
      : "At-least-once delivery";
}

function describeType(type: RuninatorType | undefined): string {
  return describeTypedValue(type, 0, { maxStructFields: 4, mapKeys: false });
}

function shortJson(value: unknown): string {
  const text = JSON.stringify(value);
  return text.length > 72 ? `${text.slice(0, 69)}…` : text;
}
</script>
