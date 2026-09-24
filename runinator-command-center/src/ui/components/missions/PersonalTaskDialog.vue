<template>
  <Modal
    title="Start a task"
    description="Choose the work and review it before an agent runs."
    width="min(680px, 100%)"
    @close="emit('close')"
  >
    <form id="personal-task-form" class="grid gap-4" @submit.prevent="advance">
      <template v-if="!reviewing">
        <label class="field-label">
          <span>What kind of work?</span>
          <select v-model="kind" class="input">
            <option value="investigate">Investigate a bug</option>
            <option value="change">Make a small change</option>
            <option value="review">Review this repository</option>
          </select>
        </label>
        <label class="field-label">
          <span>What should the agent do?</span>
          <textarea
            v-model.trim="goal"
            class="input min-h-28"
            required
            placeholder="Describe the result you want and any checks that matter."
          ></textarea>
        </label>
        <label class="field-label">
          <span>Agent</span>
          <select v-model="agent" class="input">
            <option value="codex">Codex</option>
            <option value="claude">Claude Code</option>
            <option value="copilot">GitHub Copilot</option>
          </select>
        </label>
        <div class="text-sm text-fg-muted" role="status">
          {{ readinessText }}
          <button v-if="desktop" type="button" class="btn ml-2" @click="checkReadiness">
            Check again
          </button>
        </div>
        <label class="field-label">
          <span>Source</span>
          <div class="flex gap-2">
            <input
              v-model.trim="repository"
              class="input min-w-0 flex-1"
              required
              placeholder="Repository URL"
            />
            <Button v-if="desktop" type="button" @click="pickFolder">Choose folder</Button>
          </div>
        </label>
        <label class="field-label">
          <span>Revision</span>
          <input
            v-model.trim="revision"
            class="input"
            required
            placeholder="Branch, tag, or commit"
          />
        </label>
        <p v-if="dirty" class="m-0 text-sm text-warning-fg">
          This folder has uncommitted changes. The task will use only committed files at
          {{ revision.slice(0, 12) }}.
        </p>
      </template>
      <section v-else class="grid gap-3 text-sm">
        <h3 class="m-0 text-lg">Review task</h3>
        <p class="m-0">
          <strong>{{ kindLabel }}</strong> with {{ agentLabel }}
        </p>
        <p class="m-0 whitespace-pre-wrap">{{ goal }}</p>
        <p class="m-0 break-all text-fg-muted">{{ repository }} at {{ revision }}</p>
        <p class="m-0 text-fg-muted">{{ phaseSummary }}</p>
        <p class="m-0 text-fg-muted">
          This task runs agent commands in a managed copy of the repository. It may request approval
          during the run. Review the final changes or report before reusing the recipe.
        </p>
      </section>
      <p v-if="localError || error" class="error m-0 text-sm" role="alert">
        {{ localError || error }}
      </p>
    </form>
    <template #actions>
      <Button variant="ghost" @click="reviewing ? (reviewing = false) : emit('close')">
        {{ reviewing ? "Back" : "Cancel" }}
      </Button>
      <Button
        variant="primary"
        form="personal-task-form"
        type="submit"
        :loading="starting"
        :disabled="
          starting ||
          !goal ||
          !repository ||
          !revision ||
          readiness?.installed === false ||
          readiness?.git_installed === false ||
          providerReady === false ||
          workerReady === false
        "
      >
        {{ reviewing ? "Start task" : "Review task" }}
      </Button>
    </template>
  </Modal>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { MissionAgentRuntime, QuickTaskKind } from "../../../core/services";
import {
  choosePersonalSource,
  personalAgentReadiness,
  type PersonalAgentReadiness,
} from "../../adapters/tauri/personal";
import Button from "../shared/Button.vue";
import Modal from "../shared/Modal.vue";

const props = defineProps<{
  desktop: boolean;
  providerReady: boolean | null;
  workerReady: boolean | null;
  starting: boolean;
  error: string | null;
}>();
const emit = defineEmits<{
  close: [];
  start: [
    input: {
      kind: QuickTaskKind;
      agent: MissionAgentRuntime;
      goal: string;
      repository: string;
      revision: string;
    },
  ];
}>();
const kind = ref<QuickTaskKind>("change");
const agent = ref<MissionAgentRuntime>("codex");
const goal = ref("");
const repository = ref("");
const revision = ref("");
const dirty = ref(false);
const reviewing = ref(false);
const readiness = ref<PersonalAgentReadiness | null>(null);
const localError = ref("");
const kindLabel = computed(
  () =>
    ({
      investigate: "Investigate a bug",
      change: "Make a small change",
      review: "Review this repository",
    })[kind.value],
);
const agentLabel = computed(
  () => ({ codex: "Codex", claude: "Claude Code", copilot: "GitHub Copilot" })[agent.value],
);
const phaseSummary = computed(() =>
  kind.value === "change"
    ? "The agent will implement, review, verify, and summarize the change."
    : "The agent will investigate, independently check the findings, and write a report.",
);
const readinessText = computed(() => {
  if (props.workerReady === false) {
    return "The local worker is not running. Restart the Personal runtime and check again.";
  }

  if (props.providerReady === false) {
    return "The AI command provider is unavailable. Check that the local worker is running.";
  }

  if (!props.desktop) {
    return "Check that the selected agent is installed and signed in on the worker.";
  }

  if (props.workerReady === null || props.providerReady === null) {
    return "Local worker or provider status could not be verified. Check the runtime status if the task does not start.";
  }

  if (!readiness.value) {
    return "Checking agent setup…";
  }

  if (!readiness.value.installed) {
    return `Install ${agentLabel.value} and make it available on PATH, then check again.`;
  }

  if (!readiness.value.git_installed) {
    return "Install Git and make it available on PATH, then check again.";
  }

  const signInCommand = {
    codex: "codex login",
    claude: "claude auth login",
    copilot: "gh auth login",
  }[agent.value];

  return readiness.value.authentication === "ready"
    ? `${agentLabel.value} is installed and signed in.`
    : `${agentLabel.value} is installed. Sign-in could not be verified. Run ${signInCommand}, then check again.`;
});

async function checkReadiness() {
  if (!props.desktop) {
    return;
  }

  readiness.value = null;
  localError.value = "";

  try {
    readiness.value = await personalAgentReadiness(agent.value);
  } catch (cause) {
    localError.value = cause instanceof Error ? cause.message : String(cause);
  }
}

async function pickFolder() {
  localError.value = "";

  try {
    const source = await choosePersonalSource();

    if (source) {
      repository.value = source.repository;
      revision.value = source.revision;
      dirty.value = source.dirty;
    }
  } catch (cause) {
    localError.value = cause instanceof Error ? cause.message : String(cause);
  }
}

function advance() {
  localError.value = "";

  if (!reviewing.value) {
    reviewing.value = true;
    return;
  }

  emit("start", {
    kind: kind.value,
    agent: agent.value,
    goal: goal.value,
    repository: repository.value,
    revision: revision.value,
  });
}

watch(agent, () => void checkReadiness(), { immediate: true });
</script>
