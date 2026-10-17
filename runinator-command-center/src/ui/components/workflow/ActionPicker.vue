<template>
  <div class="action-picker flex flex-col gap-1">
    <span class="text-xs text-fg-muted">
      Action
      <strong class="ml-0.5 text-danger-fg">*</strong>
    </span>

    <div v-if="selected && !open" class="action-picker-selected">
      <div class="min-w-0">
        <div class="flex min-w-0 items-baseline gap-2">
          <code class="truncate font-semibold text-fg">{{ selected.action.function_name }}</code>
          <span class="truncate text-xs text-fg-muted">{{ selected.providerLabel }}</span>
        </div>
        <p v-if="selected.action.description" class="m-0 text-xs text-fg-muted">
          {{ selected.action.description }}
        </p>
      </div>
      <button type="button" class="btn btn-sm shrink-0" @click="openPicker">
        <Icon name="search" />Change
      </button>
    </div>

    <div
      v-else-if="unavailable && !open"
      class="action-picker-selected border-warning-fg/40 bg-warning-bg"
    >
      <p class="m-0 text-xs text-warning-fg">
        <code>{{ provider }}{{ functionName ? `.${functionName}` : "" }}</code> is not registered by
        any connected worker.
      </p>
      <button type="button" class="btn btn-sm shrink-0" @click="openPicker">
        <Icon name="search" />Choose
      </button>
    </div>

    <div v-else class="action-picker-panel">
      <div class="action-picker-search">
        <Icon name="search" class="text-fg-faint" />
        <input
          ref="searchInput"
          v-model="query"
          type="search"
          placeholder="Search actions — e.g. “slack send”, “http get”, “jira comment”"
          aria-label="Search provider actions"
          role="combobox"
          aria-autocomplete="list"
          :aria-expanded="true"
          :aria-controls="listId"
          :aria-activedescendant="activeChoice ? optionId(activeChoice) : undefined"
          @keydown.down.prevent="move(1)"
          @keydown.up.prevent="move(-1)"
          @keydown.enter.prevent="activeChoice && choose(activeChoice)"
          @keydown.esc="onEscape"
        />
        <button
          v-if="selected || unavailable"
          type="button"
          class="btn btn-ghost btn-sm shrink-0"
          @click="closePicker"
        >
          Cancel
        </button>
      </div>

      <div :id="listId" class="action-picker-list" role="listbox">
        <p v-if="providersStore.loading && !providersStore.providers.length" class="hint px-3 py-2">
          Loading providers…
        </p>
        <p v-else-if="!total" class="hint px-3 py-2">
          No actions match “{{ query.trim() }}”. Try a provider name or a word from the description.
        </p>
        <template v-for="group in groups" :key="group.label">
          <div class="action-picker-group">
            {{ group.label }}
            <span class="font-mono">{{ group.choices.length }}</span>
          </div>
          <button
            v-for="choice in group.choices"
            :id="optionId(choice)"
            :key="optionId(choice)"
            type="button"
            role="option"
            class="action-picker-option"
            :class="{ active: choice === activeChoice, current: isCurrent(choice) }"
            :aria-selected="isCurrent(choice)"
            @mousemove="activeChoice = choice"
            @click="choose(choice)"
          >
            <span class="flex min-w-0 items-baseline gap-2">
              <code class="truncate font-semibold text-fg">{{ choice.action.function_name }}</code>
              <span class="truncate text-xs text-fg-muted">{{ choice.providerLabel }}</span>
              <span class="ml-auto flex shrink-0 gap-1">
                <span v-if="choice.action.pure" class="badge status-muted">Pure</span>
                <span v-if="needsCredentials(choice)" class="badge status-waiting">
                  Credentials
                </span>
              </span>
            </span>
            <span v-if="choice.action.description" class="truncate text-xs text-fg-muted">
              {{ choice.action.description }}
            </span>
          </button>
        </template>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, ref, shallowRef, useId, watch } from "vue";
import { actionChoice, rankActionChoices } from "../../../core/utils/provider-catalog";
import type { ActionChoice } from "../../../core/utils/provider-catalog";
import { useProvidersStore } from "../../adapters/pinia/providers";
import Icon from "../shared/Icon.vue";

// one searchable picker for an action step's provider and function: operators usually know what
// they want to do ("send a slack message") before they know which provider owns it.
const props = defineProps<{ provider: string; functionName: string }>();
const emit = defineEmits<{ select: [choice: { provider: string; function: string }] }>();

const providersStore = useProvidersStore();
const listId = useId();
const query = ref("");
const open = ref(false);
// shallow: choices are immutable catalog entries, and deep unwrapping recurses into RuninatorType.
const activeChoice = shallowRef<ActionChoice | null>(null);
const searchInput = ref<HTMLInputElement | null>(null);

const selected = computed(() => {
  const provider = providersStore.providers.find((item) => item.name === props.provider);
  const action = provider?.actions.find((item) => item.function_name === props.functionName);
  return provider && action ? actionChoice(provider.name, action) : null;
});
const unavailable = computed(() => Boolean(props.provider) && !selected.value);
const groups = computed(() => rankActionChoices(providersStore.providers, query.value));
const flatChoices = computed(() => groups.value.flatMap((group) => group.choices));
const total = computed(() => flatChoices.value.length);

watch(flatChoices, (choices) => {
  activeChoice.value = choices[0] ?? null;
});

onMounted(() => {
  activeChoice.value = flatChoices.value[0] ?? null;
});

function optionId(choice: ActionChoice): string {
  return `${listId}-${choice.provider}-${choice.action.function_name}`.replace(/[^\w-]/g, "_");
}

function isCurrent(choice: ActionChoice): boolean {
  return choice.provider === props.provider && choice.action.function_name === props.functionName;
}

function needsCredentials(choice: ActionChoice): boolean {
  return (
    Boolean(choice.action.authentication?.required) || choice.action.credential_scopes.length > 0
  );
}

async function openPicker() {
  open.value = true;
  query.value = "";
  await nextTick();
  searchInput.value?.focus();
}

function closePicker() {
  if (selected.value || unavailable.value) {
    open.value = false;
  }
}

// escape backs out of the picker first; only an empty picker lets it reach the dialog around it.
function onEscape(event: KeyboardEvent) {
  if (!selected.value && !unavailable.value) {
    return;
  }

  event.preventDefault();
  event.stopPropagation();
  closePicker();
}

function choose(choice: ActionChoice) {
  emit("select", { provider: choice.provider, function: choice.action.function_name });
  open.value = false;
}

function move(step: number) {
  const choices = flatChoices.value;

  if (!choices.length) {
    return;
  }

  const index = activeChoice.value ? choices.indexOf(activeChoice.value) : -1;
  activeChoice.value = choices[(index + step + choices.length) % choices.length];
  void nextTick(() => {
    if (activeChoice.value) {
      document.getElementById(optionId(activeChoice.value))?.scrollIntoView({ block: "nearest" });
    }
  });
}
</script>

<style scoped>
.action-picker-selected {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  border: 1px solid var(--border-strong);
  background: var(--surface-subtle);
  padding: var(--space-3) var(--space-4);
}

.action-picker-panel {
  border: 1px solid var(--border-strong);
  background: var(--surface);
  box-shadow: var(--shadow-control);
}

.action-picker-search {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  border-bottom: 1px solid var(--border);
  padding: var(--space-2) var(--space-3);
}

.action-picker-search input {
  border: 0;
  padding: var(--space-1) 0;
  background: transparent;
  box-shadow: none;
}

.action-picker-list {
  max-height: 320px;
  overflow-y: auto;
}

.action-picker-group {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  justify-content: space-between;
  border-bottom: 1px solid var(--border-subtle);
  background: var(--surface-muted);
  padding: var(--space-1) var(--space-4);
  color: var(--text-subtle);
  font-size: var(--text-label);
  font-weight: var(--weight-semibold);
  letter-spacing: var(--tracking-label);
  text-transform: uppercase;
}

.action-picker-option {
  display: grid;
  width: 100%;
  gap: 2px;
  border: 0;
  border-bottom: 1px solid var(--border-faint);
  border-left: 3px solid transparent;
  background: transparent;
  padding: var(--space-2) var(--space-4) var(--space-2) calc(var(--space-4) - 3px);
  text-align: left;
}

.action-picker-option:hover:not(:disabled),
.action-picker-option.active {
  border-color: var(--border-faint);
  border-left-color: var(--accent);
  background: var(--accent-soft);
}

.action-picker-option.current code::after {
  content: " ✓";
  color: var(--accent-text);
}
</style>
