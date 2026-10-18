<template>
  <section class="pane">
    <div class="flex h-full min-h-0 flex-col gap-4 overflow-y-auto">
      <div class="panel shrink-0">
        <PanelHeader
          title="Schedules"
          icon="clock"
          eyebrow="Workflows and pipelines"
          description="Every cron schedule you can view. Schedules declared in a workflow's source are saved back into that source; the rest are saved on the trigger."
        >
          <select
            v-model="scope"
            class="w-auto"
            aria-label="Schedule scope"
            @change="refreshSchedules"
          >
            <option value="user">Everything I can view</option>
            <option value="organization" :disabled="!orgs.activeOrgId">Active organization</option>
            <option value="platform">Platform</option>
          </select>
          <Button icon="refresh" :loading="schedulesLoading" @click="refreshSchedules">
            Refresh
          </Button>
          <Button icon="download" :disabled="!filteredSchedules.length" @click="downloadCsv">
            CSV
          </Button>
          <Button icon="calendar" :loading="calendarBusy" @click="downloadCalendar">.ics</Button>
        </PanelHeader>

        <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
          <MetricCard label="Schedules" :value="filteredSchedules.length" />
          <MetricCard label="Enabled" :value="enabledScheduleCount" />
          <MetricCard label="Next run" :value="nextRunLabel" />
        </div>

        <form
          v-if="scheduleDraft && editingEntry"
          class="flex flex-col gap-3 border border-accent/25 bg-accent-soft p-3"
          @submit.prevent="saveSchedule"
        >
          <div class="flex flex-wrap items-start justify-between gap-3">
            <div class="min-w-0">
              <p class="m-0 text-sm font-semibold">{{ scheduleEntryPath(editingEntry) }}</p>
              <p class="m-0 mt-1 text-xs text-fg-muted">{{ editTargetNote(editingEntry) }}</p>
            </div>
            <label class="inline-flex items-center gap-1.5 text-xs text-fg-muted">
              <input v-model="scheduleDraft.enabled" type="checkbox" class="w-auto" />
              <span>Enabled</span>
            </label>
          </div>
          <ScheduleEditor
            v-model="scheduleDraft.schedule"
            title="Recurrence"
            description="One-time, weekday, cron, or RRULE, evaluated in the chosen timezone."
          />
          <p v-if="scheduleDraftError" class="error m-0 text-xs" role="alert">
            {{ scheduleDraftError }}
          </p>
          <div class="flex gap-2">
            <Button
              variant="primary"
              type="submit"
              :loading="schedulesLoading"
              :disabled="Boolean(scheduleDraftError)"
            >
              Save schedule
            </Button>
            <Button @click="cancelScheduleEdit">Cancel</Button>
          </div>
        </form>

        <DataTable
          :columns="scheduleColumns"
          :rows="filteredSchedules"
          :row-key="scheduleEntryKey"
          :selected-key="editingEntry ? scheduleEntryKey(editingEntry) : null"
          :page-size="25"
          :loading="schedulesLoading && !store.schedules.length"
          loading-message="Loading schedules…"
          responsive="cards"
          initial-sort-key="next_run"
          initial-sort-dir="asc"
          empty-icon="clock"
          :empty-title="store.schedules.length ? 'No matches' : 'No schedules'"
          empty-description="Add a `trigger cron` to a workflow or pipeline and it appears here."
        >
          <template #cell-name="{ row }">
            <span class="flex min-w-0 flex-col">
              <span class="flex items-center gap-1.5">
                <Icon :name="row.owner.kind === 'pipeline' ? 'branch' : 'workflow'" :size="13" />
                <span class="truncate font-semibold">{{ row.owner_name }}</span>
              </span>
              <span v-if="row.namespace" class="truncate text-xs text-fg-muted">
                {{ row.namespace }}
              </span>
            </span>
          </template>
          <template #cell-schedule="{ row }">{{ describeSchedule(row.schedule) }}</template>
          <template #cell-next_run="{ row }">
            <span :class="{ 'text-fg-muted': !row.owner.trigger.enabled }">
              {{ nextRun(row) }}
            </span>
          </template>
          <template #cell-status="{ row }">
            <StatusBadge :status="row.owner.trigger.enabled" false-label="Paused" />
          </template>
          <template #cell-source="{ row }">
            <span class="text-xs text-fg-muted">{{ sourceLabel(row) }}</span>
          </template>
          <template #cell-actions="{ row }">
            <span class="inline-flex justify-end gap-1">
              <Button
                variant="ghost"
                icon="edit"
                icon-only
                :disabled="scheduleEditTarget(row) === 'unavailable'"
                :title="
                  scheduleEditTarget(row) === 'unavailable'
                    ? 'Edit this schedule in its workflow source'
                    : 'Edit schedule'
                "
                @click.stop="startScheduleEdit(row)"
              />
              <Button
                variant="ghost"
                icon="chevron-right"
                icon-only
                :title="row.owner.kind === 'pipeline' ? 'Open pipeline' : 'Open workflow'"
                @click.stop="openOwner(row)"
              />
            </span>
          </template>
        </DataTable>
      </div>

      <div class="panel shrink-0">
        <PanelHeader
          title="Calendar sync"
          icon="calendar"
          eyebrow="Outlook and iCalendar"
          description="Create a private, revocable feed URL that Outlook, Apple Calendar, or any RFC 5545 client refreshes automatically. It uses the scope selected above."
        >
          <Button
            v-if="!calendarUrl"
            variant="primary"
            icon="link"
            :loading="calendarBusy"
            @click="createSubscription"
          >
            Create sync URL
          </Button>
        </PanelHeader>

        <div v-if="calendarUrl" class="flex flex-col gap-2">
          <p class="m-0 text-xs text-fg-muted">
            In Outlook, choose Add calendar → Subscribe from web. Treat this URL like a secret;
            resource grants are rechecked on every refresh.
          </p>
          <div class="flex items-center gap-2">
            <input
              :value="calendarUrl"
              readonly
              class="min-w-0 flex-1"
              aria-label="Calendar subscription URL"
            />
            <Button icon="copy" @click="copyCalendarUrl">Copy</Button>
            <Button variant="danger" :loading="calendarBusy" @click="revokeSubscription">
              Revoke
            </Button>
          </div>
          <span v-if="calendarCopyStatus" class="text-xs text-fg-muted" role="status">
            {{ calendarCopyStatus }}
          </span>
        </div>
      </div>

      <div class="panel shrink-0">
        <PanelHeader
          title="Freeze windows"
          icon="pause"
          eyebrow="Operational safety"
          description="Suspend cron firing for one workflow, an org, or the platform. Freeze only the scope you intend; times are entered locally and stored in UTC."
        >
          <label class="inline-flex items-center gap-1.5 text-xs text-fg-muted">
            <input v-model="store.activeOnly" type="checkbox" class="w-auto" @change="refresh" />
            <span>Active only</span>
          </label>
          <Button icon="refresh" :loading="loading" @click="refresh">Refresh</Button>
          <Button v-if="canManage" icon="plus" :disabled="loading" @click="startCreate">
            New window
          </Button>
        </PanelHeader>

        <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
          <MetricCard label="Visible windows" :value="filteredWindows.length" />
          <MetricCard label="Active now" :value="activeWindowCount" />
          <MetricCard label="Upcoming" :value="upcomingWindowCount" />
        </div>

        <form
          v-if="draft"
          class="flex flex-col gap-3 border border-accent/25 bg-accent-soft p-3"
          @submit.prevent="save"
        >
          <div
            class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4 [&_label]:flex [&_label]:flex-col [&_label]:gap-1 [&_label]:text-xs [&_label]:text-fg-muted"
          >
            <label>
              <span>Name</span>
              <input
                v-model.trim="draft.name"
                required
                minlength="2"
                maxlength="100"
                placeholder="December change freeze"
              />
            </label>
            <label>
              <span>Workflow</span>
              <select v-model="draftWorkflowId">
                <option value="">All workflows</option>
                <option v-for="option in workflowOptions" :key="option.id" :value="option.id">
                  {{ option.label }}
                </option>
              </select>
            </label>
            <label class="sm:col-span-2">
              <span>Reason</span>
              <input v-model="draftReason" maxlength="500" placeholder="holiday change freeze" />
            </label>
            <label class="!flex-row items-center gap-2 self-end [&>input]:w-auto">
              <input v-model="draft.enabled" type="checkbox" />
              <span>Enabled</span>
            </label>
          </div>
          <ScheduleEditor
            v-if="draft.schedule"
            v-model="draft.schedule"
            window
            title="Freeze recurrence"
            description="Use one shared calendar model for one-time, weekday, cron, or RRULE freeze windows."
          />
          <p v-if="scheduleError" class="error m-0 text-xs" role="alert">
            {{ scheduleError }}
          </p>
          <div class="flex gap-2">
            <Button
              variant="primary"
              type="submit"
              :loading="loading"
              :disabled="Boolean(scheduleError)"
            >
              {{ editingId ? "Save window" : "Create window" }}
            </Button>
            <Button @click="cancelEdit">Cancel</Button>
          </div>
        </form>

        <DataTable
          :columns="columns"
          :rows="filteredWindows"
          row-key="id"
          :page-size="25"
          :loading="loading"
          loading-message="Loading freeze windows…"
          responsive="cards"
          initial-sort-key="starts_at"
          initial-sort-dir="desc"
          empty-icon="pause"
          :empty-title="store.freezeWindows.length ? 'No matches' : 'No freeze windows'"
          empty-description="A freeze window suspends cron trigger firing over a date range."
        >
          <template #cell-scope="{ row }">{{ scopeLabel(row) }}</template>
          <template #cell-starts_at="{ row }">{{
            row.schedule ? describeSchedule(row.schedule) : formatDate(row.starts_at)
          }}</template>
          <template #cell-ends_at="{ row }">{{ formatDate(row.ends_at) }}</template>
          <template #cell-state="{ row }">
            <span class="badge" :class="windowStateClass(row)">{{ stateLabel(row) }}</span>
          </template>
          <template #cell-actions="{ row }">
            <span class="inline-flex justify-end gap-1">
              <Button
                variant="ghost"
                icon="edit"
                icon-only
                :disabled="!canManage"
                title="Edit"
                @click.stop="startEdit(row)"
              />
              <Button
                variant="ghost"
                icon="trash"
                icon-only
                :disabled="!canManage"
                title="Delete"
                @click.stop="remove(row.id)"
              />
            </span>
          </template>
        </DataTable>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import DataTable, { type DataTableColumn } from "../components/shared/DataTable.vue";
import Button from "../components/shared/Button.vue";
import Icon from "../components/shared/Icon.vue";
import MetricCard from "../components/shared/MetricCard.vue";
import PanelHeader from "../components/shared/PanelHeader.vue";
import ScheduleEditor from "../components/shared/ScheduleEditor.vue";
import StatusBadge from "../components/shared/StatusBadge.vue";
import { useSchedulesStore } from "../../ui/adapters/pinia/schedules";
import { useAppStore } from "../../ui/adapters/pinia/app";
import { useActionsStore } from "../../ui/adapters/pinia/actions";
import { useOrgsStore } from "../../ui/adapters/pinia/orgs";
import { usePipelineStore } from "../../ui/adapters/pinia/pipeline";
import { useWorkflowsStore } from "../../ui/adapters/pinia/workflows";
import type {
  CalendarScope,
  FreezeWindow,
  NewFreezeWindow,
  ScheduleEntry,
} from "../../core/domain/models";
import type { ScheduleEdit } from "../../core/services/schedules";
import {
  calendarSubscriptionUrl,
  createCalendarSubscription,
  deleteCalendarSubscription,
  downloadScheduleCalendar,
} from "../../core/api/commandCenterApi";
import { downloadBlob } from "../adapters/browser/files";
import { errorMessage, formatDate } from "../../core/utils/format";
import {
  scheduleEditTarget,
  scheduleEntryKey,
  scheduleEntryPath,
  schedulesToCsv,
} from "../../core/utils/schedule-entries";
import {
  defaultSchedule,
  describeSchedule,
  previewSchedule,
  validateSchedule,
} from "../../core/workflow/schedule";

const store = useSchedulesStore();
const app = useAppStore();
const actions = useActionsStore();
const orgs = useOrgsStore();
const pipelines = usePipelineStore();
const workflows = useWorkflowsStore();
const loading = ref(false);
const draft = ref<NewFreezeWindow | null>(null);
const editingId = ref<string | null>(null);
const calendarBusy = ref(false);
const calendarUrl = ref("");
const calendarSubscriptionId = ref("");
const calendarCopyStatus = ref("");
const schedulesLoading = ref(false);
const editingEntry = ref<ScheduleEntry | null>(null);
const scheduleDraft = ref<ScheduleEdit | null>(null);

const canManage = computed(() => actions.has("schedules:manage"));

const scope = computed({
  get: () => store.scope,
  set: (value: CalendarScope) => {
    store.scope = value;
  },
});

function scopeOrgId(): string | null {
  return store.scope === "organization" ? orgs.activeOrgId : null;
}

// --- schedules -------------------------------------------------------------------------------

const scheduleColumns: DataTableColumn<ScheduleEntry>[] = [
  {
    key: "name",
    label: "Name",
    sortable: true,
    mobile: true,
    value: (row: ScheduleEntry) => scheduleEntryPath(row),
  },
  {
    key: "schedule",
    label: "Schedule",
    mobile: true,
    value: (row: ScheduleEntry) => describeSchedule(row.schedule),
  },
  {
    key: "next_run",
    label: "Next run",
    sortable: true,
    mobile: true,
    value: (row: ScheduleEntry) => nextRunTime(row) ?? Number.POSITIVE_INFINITY,
  },
  {
    key: "status",
    label: "Status",
    sortable: true,
    mobile: true,
    width: "96px",
    value: (row: ScheduleEntry) => (row.owner.trigger.enabled ? 0 : 1),
  },
  { key: "source", label: "Source", priority: "low" },
  { key: "actions", label: "", align: "right", width: "84px", mobile: true },
];

const filteredSchedules = computed(() => {
  const query = app.normalizedSearch;

  if (!query) {
    return store.schedules;
  }

  return store.schedules.filter((entry) =>
    [scheduleEntryPath(entry), describeSchedule(entry.schedule), entry.owner.kind].some((value) =>
      value.toLowerCase().includes(query),
    ),
  );
});

const enabledScheduleCount = computed(
  () => filteredSchedules.value.filter((entry) => entry.owner.trigger.enabled).length,
);

// the trigger's stored next execution is authoritative; a preview covers rows not yet claimed.
function nextRunTime(entry: ScheduleEntry): number | null {
  if (!entry.owner.trigger.enabled) {
    return null;
  }

  const stored = entry.owner.trigger.next_execution;

  if (stored) {
    return Date.parse(stored);
  }

  return previewSchedule(entry.schedule, 1).at(0)?.getTime() ?? null;
}

function nextRun(entry: ScheduleEntry): string {
  if (!entry.owner.trigger.enabled) {
    return "Paused";
  }

  const time = nextRunTime(entry);

  return time === null ? "—" : formatDate(new Date(time).toISOString());
}

const nextRunLabel = computed(() => {
  const times = filteredSchedules.value
    .map(nextRunTime)
    .filter((time): time is number => time !== null);

  return times.length ? formatDate(new Date(Math.min(...times)).toISOString()) : "—";
});

function sourceLabel(entry: ScheduleEntry): string {
  if (entry.owner.kind === "pipeline") {
    return "Pipeline trigger";
  }

  return entry.declared_in_source ? "Workflow source" : "Added manually";
}

function editTargetNote(entry: ScheduleEntry): string {
  if (entry.owner.kind === "pipeline") {
    return "Saved on the pipeline trigger; the pipeline's source renders from it.";
  }

  return entry.declared_in_source
    ? "Saved into the workflow's source as a new revision, then re-materialized."
    : "Saved on this manually added trigger.";
}

async function refreshSchedules() {
  schedulesLoading.value = true;

  try {
    await store.refreshSchedules(scopeOrgId());
  } finally {
    schedulesLoading.value = false;
  }
}

function startScheduleEdit(entry: ScheduleEntry) {
  editingEntry.value = entry;
  scheduleDraft.value = {
    schedule: structuredClone(entry.schedule),
    enabled: entry.owner.trigger.enabled,
  };
}

function cancelScheduleEdit() {
  editingEntry.value = null;
  scheduleDraft.value = null;
}

const scheduleDraftError = computed(() =>
  scheduleDraft.value ? validateSchedule(scheduleDraft.value.schedule) : "",
);

async function saveSchedule() {
  if (!editingEntry.value || !scheduleDraft.value || scheduleDraftError.value) {
    return;
  }

  schedulesLoading.value = true;

  try {
    const saved = await store.saveSchedule(editingEntry.value, scheduleDraft.value, scopeOrgId());

    if (saved) {
      cancelScheduleEdit();
    }
  } finally {
    schedulesLoading.value = false;
  }
}

function openOwner(entry: ScheduleEntry) {
  if (entry.owner.kind === "pipeline") {
    pipelines.selectedPipelineId = entry.owner.trigger.pipeline_id;
    app.activeTab = "Pipelines";
    return;
  }

  const workflowId = entry.owner.trigger.workflow_id;
  const workflow = workflows.workflows.find((candidate) => candidate.id === workflowId);

  if (workflow) {
    void workflows.selectWorkflow(workflow);
  }

  app.activeTab = "Workflows";
}

function downloadCsv() {
  const blob = new Blob([schedulesToCsv(filteredSchedules.value)], {
    type: "text/csv;charset=utf-8",
  });
  downloadBlob("runinator-schedules.csv", blob);
}

async function downloadCalendar() {
  calendarBusy.value = true;

  try {
    const blob = await downloadScheduleCalendar(store.scope, scopeOrgId());
    downloadBlob("runinator-schedules.ics", blob);
  } catch (error) {
    app.setError(errorMessage(error));
  } finally {
    calendarBusy.value = false;
  }
}

// --- calendar sync ---------------------------------------------------------------------------

async function createSubscription() {
  calendarBusy.value = true;
  calendarCopyStatus.value = "";

  try {
    const secret = await createCalendarSubscription(store.scope, scopeOrgId());
    calendarSubscriptionId.value = secret.subscription.id;
    calendarUrl.value = calendarSubscriptionUrl(secret.token, app.serviceUrl);
  } catch (error) {
    app.setError(errorMessage(error));
  } finally {
    calendarBusy.value = false;
  }
}

async function copyCalendarUrl() {
  try {
    await navigator.clipboard.writeText(calendarUrl.value);
    calendarCopyStatus.value = "Copied to clipboard.";
  } catch {
    calendarCopyStatus.value = "Select the URL and copy it manually.";
  }
}

async function revokeSubscription() {
  if (!calendarSubscriptionId.value) {
    return;
  }

  calendarBusy.value = true;

  try {
    await deleteCalendarSubscription(calendarSubscriptionId.value);
    calendarUrl.value = "";
    calendarSubscriptionId.value = "";
    calendarCopyStatus.value = "";
  } catch (error) {
    app.setError(errorMessage(error));
  } finally {
    calendarBusy.value = false;
  }
}

// --- freeze windows --------------------------------------------------------------------------

const columns: DataTableColumn<FreezeWindow>[] = [
  { key: "name", label: "Name", sortable: true, mobile: true },
  { key: "scope", label: "Scope" },
  { key: "starts_at", label: "Schedule", sortable: true },
  { key: "ends_at", label: "Current / next end", sortable: true },
  { key: "state", label: "State", width: "96px" },
  { key: "reason", label: "Reason", priority: "low" },
  { key: "actions", label: "", align: "right", width: "84px", mobile: true },
];

const workflowOptions = computed(() =>
  workflows.workflows
    .filter((workflow): workflow is typeof workflow & { id: string } => Boolean(workflow.id))
    .map((workflow) => ({
      id: workflow.id,
      label: workflow.namespace ? `${workflow.namespace}.${workflow.name}` : workflow.name,
    }))
    .sort((left, right) => left.label.localeCompare(right.label)),
);

function workflowLabel(workflowId: string): string {
  return workflowOptions.value.find((option) => option.id === workflowId)?.label ?? workflowId;
}

function scopeLabel(window: FreezeWindow): string {
  if (window.workflow_id) {
    return workflowLabel(window.workflow_id);
  }

  return window.org_id ? "All workflows in org" : "Platform";
}

// "in effect right now" is the question an operator actually has when a schedule looks stuck.
function stateLabel(window: FreezeWindow): string {
  if (!window.enabled) {
    return "disabled";
  }

  const now = Date.now();

  if (Date.parse(window.starts_at) > now) {
    return "upcoming";
  }

  return Date.parse(window.ends_at) > now ? "active" : "expired";
}

function windowStateClass(window: FreezeWindow): string {
  switch (stateLabel(window)) {
    case "active":
      return "status-running";
    case "upcoming":
      return "status-waiting";
    default:
      return "status-muted";
  }
}

const filteredWindows = computed(() => {
  const query = app.normalizedSearch;

  if (!query) {
    return store.freezeWindows;
  }

  return store.freezeWindows.filter((window) =>
    [
      window.name,
      window.reason ?? "",
      window.workflow_id ? workflowLabel(window.workflow_id) : "",
    ].some((value) => value.toLowerCase().includes(query)),
  );
});
const activeWindowCount = computed(
  () => filteredWindows.value.filter((window) => stateLabel(window) === "active").length,
);
const upcomingWindowCount = computed(
  () => filteredWindows.value.filter((window) => stateLabel(window) === "upcoming").length,
);

const draftWorkflowId = computed({
  get: () => draft.value?.workflow_id ?? "",
  set: (value: string) => {
    if (draft.value) {
      draft.value.workflow_id = value.trim() ? value.trim() : null;
    }
  },
});

const draftReason = computed({
  get: () => draft.value?.reason ?? "",
  set: (value: string) => {
    if (draft.value) {
      draft.value.reason = value.trim() ? value : null;
    }
  },
});

const scheduleError = computed(() => {
  if (!draft.value) {
    return "";
  }

  return draft.value.schedule
    ? validateSchedule(draft.value.schedule, true)
    : "Choose a freeze recurrence.";
});

function startCreate() {
  const now = new Date();
  const tomorrow = new Date(now.getTime() + 24 * 60 * 60 * 1000);
  editingId.value = null;
  draft.value = {
    org_id: null,
    workflow_id: null,
    name: "",
    reason: null,
    starts_at: now.toISOString(),
    ends_at: tomorrow.toISOString(),
    schedule: defaultSchedule(true),
    enabled: true,
  };
}

function startEdit(window: FreezeWindow) {
  editingId.value = window.id;
  draft.value = {
    org_id: window.org_id ?? null,
    workflow_id: window.workflow_id ?? null,
    name: window.name,
    reason: window.reason ?? null,
    starts_at: window.starts_at,
    ends_at: window.ends_at,
    schedule: window.schedule ?? {
      recurrence: { kind: "once", at: window.starts_at },
      timezone: "UTC",
      duration_seconds: Math.max(
        1,
        Math.round((Date.parse(window.ends_at) - Date.parse(window.starts_at)) / 1000),
      ),
    },
    enabled: window.enabled,
  };
}

function cancelEdit() {
  draft.value = null;
  editingId.value = null;
}

async function refresh() {
  loading.value = true;

  try {
    await store.refreshFreezeWindows();
  } finally {
    loading.value = false;
  }
}

async function save() {
  if (!draft.value || scheduleError.value) {
    return;
  }

  loading.value = true;

  try {
    const saved = await store.saveFreezeWindow(draft.value, editingId.value ?? undefined);

    if (saved) {
      cancelEdit();
    }
  } finally {
    loading.value = false;
  }
}

async function remove(windowId: string) {
  const freezeWindow = store.freezeWindows.find((candidate) => candidate.id === windowId);

  if (!freezeWindow || !window.confirm(`Delete freeze window “${freezeWindow.name}”?`)) {
    return;
  }

  loading.value = true;

  try {
    await store.removeFreezeWindow(windowId);
  } finally {
    loading.value = false;
  }
}

onMounted(() => {
  void refresh();
  void refreshSchedules();
});
</script>
