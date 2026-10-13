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
            <span class="font-mono text-fg-muted">fn</span>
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

      <nav
        class="flex flex-wrap gap-4 border-b border-border pb-2 text-xs"
        aria-label="On this page"
      >
        <a
          href="#api-signature"
          class="text-accent-text hover:underline"
          @click.prevent="jumpTo('api-signature')"
          >Signature</a
        >
        <a
          href="#provider-action-inputs"
          class="text-accent-text hover:underline"
          @click.prevent="jumpTo('provider-action-inputs')"
          >Parameters</a
        >
        <a
          href="#provider-action-outputs"
          class="text-accent-text hover:underline"
          @click.prevent="jumpTo('provider-action-outputs')"
          >Returns</a
        >
        <a
          href="#api-example"
          class="text-accent-text hover:underline"
          @click.prevent="jumpTo('api-example')"
          >REXRAP usage</a
        >
      </nav>
      <section aria-labelledby="api-signature" class="min-w-0">
        <h3 id="api-signature" class="api-heading">Signature</h3>
        <pre class="api-code"><code>{{ signature }}</code></pre>
        <p class="hint mt-2 mb-0">
          ? marks an optional argument. Record fields and their types are shown in full.
        </p>
      </section>
      <section class="grid gap-2" aria-labelledby="provider-action-inputs">
        <div class="flex items-center justify-between gap-2">
          <h3 id="provider-action-inputs" class="api-heading">Parameters</h3>
          <span class="text-xs text-fg-muted">{{ currentAction.parameters.length }}</span>
        </div>
        <div
          v-if="!currentAction.parameters.length"
          class="rounded-md border border-dashed border-border px-3 py-3 text-xs text-fg-muted"
        >
          This action takes no inputs.
        </div>
        <ul v-else class="m-0 list-none p-0">
          <li
            v-for="param in currentAction.parameters"
            :key="param.name"
            class="border-b border-border-subtle py-3"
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

      <section class="grid gap-2" aria-labelledby="provider-action-outputs">
        <div class="flex items-center justify-between gap-2">
          <h3 id="provider-action-outputs" class="api-heading">Returns</h3>
          <span class="text-xs text-fg-muted">{{ currentAction.results.length }}</span>
        </div>
        <div
          v-if="!currentAction.results.length"
          class="rounded-md border border-dashed border-border px-3 py-3 text-xs text-fg-muted"
        >
          This action declares no outputs.
        </div>
        <ul v-else class="m-0 list-none p-0">
          <li
            v-for="result in currentAction.results"
            :key="result.name"
            class="border-b border-border-subtle py-3"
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
      <p v-if="currentAction.open_results" class="hint">Additional output fields are allowed.</p>
      <section aria-labelledby="api-example" class="min-w-0">
        <h3 id="api-example" class="api-heading">REXRAP usage</h3>
        <p class="mt-0 mb-2 text-xs text-fg-subtle">
          Use this call inside a workflow. Supply required arguments through workflow parameters;
          credentials may also be supplied by the declared authentication policy.
        </p>
        <pre class="api-code"><code>{{ example }}</code></pre>
        <p v-if="entry" class="hint mt-2 mb-0">
          This import pins version {{ entry.version }}. Publishing or promoting an alias does not
          change that contract.
        </p>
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
  PackageCatalogEntry,
} from "../../../core/domain/models";
import { qualifiedPackageName } from "../../../core/domain/models";
import { apiType, callableExample, callableSignature } from "../../../core/utils/package-api";
import Icon from "../shared/Icon.vue";
const props = defineProps<{
  provider: ProviderMetadata;
  action: ActionMetadata;
  entry?: PackageCatalogEntry | null;
}>();
const emit = defineEmits<{ back: [] }>();
const currentProvider = computed(() => props.provider);
const currentAction = computed(() => props.action);
const signature = computed(() => callableSignature(props.action));
const example = computed(() =>
  props.entry
    ? callableExample(props.action, props.entry)
    : callableExample(props.action).replace("provider.", `${props.provider.name}.`),
);

function jumpTo(id: string) {
  document.getElementById(id)?.scrollIntoView({ behavior: "smooth", block: "start" });
}

const copiedReference = ref(false);
const reference = computed(() =>
  props.entry
    ? `packages.${qualifiedPackageName({ namespace: props.entry.namespace, name: props.entry.package_name })}.${props.action.function_name}`
    : `${props.provider.name}.${props.action.function_name}`,
);
let copiedTimer: ReturnType<typeof window.setTimeout> | null = null;

async function copyReference() {
  try {
    await navigator.clipboard.writeText(reference.value);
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
  return apiType(type);
}

function shortJson(value: unknown): string {
  const text = JSON.stringify(value);
  return text.length > 72 ? `${text.slice(0, 69)}…` : text;
}
</script>

<style scoped>
.api-heading {
  margin: 0 0 0.75rem;
  padding-bottom: 0.5rem;
  border-bottom: 1px solid var(--color-border);
  font-size: 0.875rem;
  font-weight: 600;
  scroll-margin-top: 1rem;
}
.api-code {
  margin: 0;
  padding: 1rem;
  border: 1px solid var(--color-border-subtle);
  border-radius: 0.375rem;
  background: var(--color-surface-subtle);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  line-height: 1.8;
}
</style>
