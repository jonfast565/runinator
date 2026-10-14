import { errorMessage } from "../../utils/format";
import { browserPreferences, type PreferenceStorage } from "../preference-storage";
import { defaultApi, type WorkflowsRunsApi } from "../../api/ports/workflows-runs";

import type { ManagedRunOverrideOptions } from "../../api/commandCenterApi";
import {
  workflowEffectId,
  type GateRecord,
  type JsonRecord,
  type RunSummary,
  type WorkflowEffect,
  type WorkflowRunDetail,
} from "../../domain/models";
import { asJsonRecord, isJsonRecord, jsonRecordArray } from "../../domain/json";

import { isCursorPaused } from "../../domain/models/workflow-state";
import { describeBulkResult, runBulk } from "../../utils/bulk";

import { mergeById } from "../../utils/merge";
import { isActiveRunStatus } from "../../utils/status";

import { nodeRef, nodeRefId } from "../../workflow/index";

import { buildInputSkeleton } from "../../workflow/editor-defaults";
import type { WorkflowServiceHost } from "./host";
import {
  WatchExpressionStorage,
  type WatchExpressionRepository,
  createWorkflowRunWatchService,
} from "./run-watches";

const MAX_OPEN_RUN_TABS = 8;
const RECENT_RUNS_REFRESH_DEBOUNCE_MS = 300;
// worker status/chunk events often arrive in bursts; coalesce detail refetches so the UI tracks the
// latest VM state without stampeding /workflow_runs/:id on every broker result.
const WORKFLOW_RUN_DETAIL_REFRESH_DEBOUNCE_MS = 75;
const DEBUG_PRESET_PREFIX = "runinator.debug.";

interface DebugPreset {
  breakpoints: string[];
  pauseOnFailure: boolean;
}

/** Pick typed file descriptors out of nested form data without mistaking ordinary JSON for files. */
function collectFileIds(value: unknown): string[] {
  const ids = new Set<string>();

  const visit = (candidate: unknown) => {
    if (Array.isArray(candidate)) {
      candidate.forEach(visit);
      return;
    }

    if (!candidate || typeof candidate !== "object") {
      return;
    }

    const record = candidate as Record<string, unknown>;

    if (
      typeof record.id === "string" &&
      typeof record.name === "string" &&
      typeof record.path === "string" &&
      typeof record.mime_type === "string" &&
      typeof record.size_bytes === "number" &&
      typeof record.sha256 === "string"
    ) {
      ids.add(record.id);
      return;
    }

    Object.values(record).forEach(visit);
  };

  visit(value);
  return [...ids];
}

export function createWorkflowRunService(
  host: WorkflowServiceHost,
  api: WorkflowsRunsApi = defaultApi,
  preferences: PreferenceStorage = browserPreferences,
  watches: WatchExpressionRepository = new WatchExpressionStorage(preferences),
) {
  function loadDebugPreset(workflowId: string): DebugPreset {
    try {
      const value: unknown = JSON.parse(
        preferences.getItem(`${DEBUG_PRESET_PREFIX}${workflowId}`) ?? "{}",
      );
      const record = isJsonRecord(value) ? value : {};
      return {
        breakpoints: (Array.isArray(record.breakpoints) ? record.breakpoints : []).filter(
          (entry): entry is string => typeof entry === "string",
        ),
        pauseOnFailure: record.pauseOnFailure === true,
      };
    } catch {
      return { breakpoints: [], pauseOnFailure: false };
    }
  }

  function saveDebugPreset(workflowId: string, preset: DebugPreset) {
    preferences.setItem(`${DEBUG_PRESET_PREFIX}${workflowId}`, JSON.stringify(preset));
  }

  const { internal } = host;
  const watchService = createWorkflowRunWatchService(host, watches);
  const asRecord = asJsonRecord;
  const isRecord = isJsonRecord;
  const asArray = jsonRecordArray;

  function getTransition(key: string): string {
    const transitions = asRecord(host.state.stepEditor.nodeDraft.transitions);
    return nodeRefId(transitions[key]) ?? "";
  }

  function setTransition(key: string, value: string) {
    const draft = host.state.stepEditor.nodeDraft;
    const transitions = { ...asRecord(draft.transitions) };

    if (value) {
      transitions[key] = nodeRef(value);
    } else {
      Reflect.deleteProperty(transitions, key);
    }

    host.state.stepEditor.nodeDraft = { ...draft, transitions };
    host.state.isDirty = true;
    host.notify();
  }

  async function runSelectedWorkflow(debug = false) {
    const workflow = host.getSelectedWorkflow();

    if (!workflow?.id || !workflow.enabled) {
      host.ctx.setError(workflow ? "Workflow is disabled" : "No workflow selected");
      return;
    }

    if (host.selectedWorkflowHasInputs()) {
      host.state.runInputDraft = buildInputSkeleton(host.getSelectedWorkflowInputType());
      host.state.runInputDebug = debug;
      host.state.runInputOpen = true;
      host.notify();
      return;
    }

    await launchWorkflowRun(debug, {});
    host.notify();
  }

  async function runSelectedWorkflowDebug() {
    return runSelectedWorkflow(true);
  }

  function closeRunInput() {
    host.state.runInputOpen = false;
    host.notify();
  }

  async function confirmRunInput() {
    const debug = host.state.runInputDebug;
    const parameters = host.state.runInputDraft;
    host.state.runInputOpen = false;
    await launchWorkflowRun(debug, parameters);
    host.notify();
  }

  async function launchWorkflowRun(debug: boolean, parameters: JsonRecord) {
    const workflow = host.getSelectedWorkflow();

    const workflowId = workflow?.id;

    if (!workflowId || !workflow.enabled) {
      host.ctx.setError(workflow ? "Workflow is disabled" : "No workflow selected");
      return;
    }

    const response = await host.ctx.runOperation(
      debug
        ? `Running workflow ${workflow.name} in debug mode`
        : `Running workflow ${workflow.name}`,
      () =>
        api.createWorkflowRun(workflowId, {
          debug,
          parameters,
          fileIds: collectFileIds(parameters),
        }),
    );
    host.state.selectedWorkflowRunId = response.id;
    host.ctx.setStatus(`${debug ? "Debug workflow run" : "Workflow run"} queued: ${response.id}`);
    await fetchWorkflowRunDetail(response.id);

    if (debug) {
      await applyDebugPreset(workflowId);
    }

    await fetchRecentWorkflowRuns();
    host.ctx.activeTab = "Runs";
    host.notify();
  }

  async function stepSelectedWorkflowRun() {
    if (!host.state.workflowRunDetail || !host.canStepWorkflowRun()) {
      return;
    }

    const runId = host.state.workflowRunDetail.run.id;
    const cursor = selectedCursorId();
    const response = await host.ctx.runOperation(`Stepping workflow run ${runId}`, () =>
      api.stepWorkflowRun(runId, cursor),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to step workflow run");
      return;
    }

    host.ctx.setStatus(response.message || `Workflow run ${runId} stepped`);
    await fetchWorkflowRunDetail(runId, true);
    host.notify();
  }

  /**
   * the branch the debugger controls act on: the operator's selection while it is still live, else
   * the first parked one, else the primary. resolved from state rather than by calling back into
   * the service, which would make the service's inferred type circular.
   */
  function selectedCursorId(): string | null {
    const detail = host.state.workflowRunDetail;
    const cursors = detail?.cursors ?? [];

    if (cursors.length === 0) {
      return null;
    }

    const chosen = host.state.selectedCursorId;

    if (chosen && cursors.some((cursor) => cursor.continuation_id === chosen)) {
      return chosen;
    }

    const parked = cursors.find(isCursorPaused);
    return (parked ?? cursors.at(0))?.continuation_id ?? null;
  }

  /** point the debugger controls at one thread of control. */
  function selectCursor(cursorId: string) {
    host.state.selectedCursorId = cursorId;
    host.notify();
  }

  async function continueSelectedWorkflowRun() {
    if (!host.state.workflowRunDetail || !host.canContinueWorkflowRun()) {
      return;
    }

    const runId = host.state.workflowRunDetail.run.id;
    const response = await host.ctx.runOperation(`Continuing workflow run ${runId}`, () =>
      api.continueWorkflowRun(runId, selectedCursorId()),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to continue workflow run");
      return;
    }

    host.ctx.setStatus(response.message || `Workflow run ${runId} continued`);
    await fetchWorkflowRunDetail(runId, true);
    host.notify();
  }

  async function setBreakpoints(breakpoints: string[]) {
    if (!host.state.workflowRunDetail || !host.isDebugRun()) {
      return;
    }

    const runId = host.state.workflowRunDetail.run.id;
    const normalized = [...new Set(breakpoints)].sort();
    const response = await host.ctx.runOperation(
      `Updating breakpoints for workflow run ${runId}`,
      () => api.setWorkflowRunBreakpoints(runId, normalized),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to update breakpoints");
      return;
    }

    host.ctx.setStatus(response.message || `Updated breakpoints for workflow run ${runId}`);
    const workflowId = host.getWorkflowRunWorkflow()?.id;

    if (workflowId) {
      const preset = loadDebugPreset(workflowId);
      saveDebugPreset(workflowId, { ...preset, breakpoints: normalized });
    }

    host.notify();
    await fetchWorkflowRunDetail(runId, true);
  }

  async function toggleBreakpoint(nodeId: string) {
    const current = host.getCurrentBreakpoints();
    const next = current.includes(nodeId)
      ? current.filter((breakpoint) => breakpoint !== nodeId)
      : [...current, nodeId];
    await setBreakpoints(next);
  }

  async function clearBreakpoints() {
    await setBreakpoints([]);
  }

  async function setPauseOnFailure(enabled: boolean) {
    const detail = host.state.workflowRunDetail;

    if (!detail || !host.isDebugRun()) {
      return;
    }

    const response = await host.ctx.runOperation("Updating pause on failure", () =>
      api.setWorkflowRunPauseOnFailure(detail.run.id, enabled),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to update pause on failure");
      return;
    }

    const workflowId = host.getWorkflowRunWorkflow()?.id;

    if (workflowId) {
      const preset = loadDebugPreset(workflowId);
      saveDebugPreset(workflowId, { ...preset, pauseOnFailure: enabled });
    }

    await fetchWorkflowRunDetail(detail.run.id, true);
    host.notify();
  }

  async function applyDebugPreset(workflowId: string) {
    const preset = loadDebugPreset(workflowId);
    const workflow = host.getWorkflowRunWorkflow();
    const valid = new Set(
      jsonRecordArray(workflow?.definition.nodes)
        .map((node) => node.id)
        .filter((id): id is string => typeof id === "string"),
    );
    const breakpoints = preset.breakpoints.filter((id) => valid.has(id));

    if (breakpoints.length !== preset.breakpoints.length) {
      saveDebugPreset(workflowId, { ...preset, breakpoints });
    }

    await setBreakpoints(breakpoints);
    await setPauseOnFailure(preset.pauseOnFailure);
  }

  async function runToNode(nodeId: string) {
    const detail = host.state.workflowRunDetail;
    const cursor = selectedCursorId();

    if (!detail || !cursor || !host.isSelectedCursorPaused()) {
      return;
    }

    const response = await host.ctx.runOperation(`Running selected branch to ${nodeId}`, () =>
      api.runWorkflowToNode(detail.run.id, cursor, nodeId),
    );

    if (!response.success) {
      host.ctx.setError(response.message || `Failed to run to ${nodeId}`);
      return;
    }

    host.ctx.setStatus(response.message);
    await fetchWorkflowRunDetail(detail.run.id, true);
    host.notify();
  }

  async function cancelSelectedWorkflowRun() {
    if (!host.state.workflowRunDetail || !host.canCancelWorkflowRun()) {
      return;
    }

    const runId = host.state.workflowRunDetail.run.id;
    const response = await host.ctx.runOperation(`Canceling workflow run ${runId}`, () =>
      api.cancelWorkflowRun(runId),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to cancel workflow run");
      return;
    }

    host.ctx.setStatus(response.message || `Workflow run ${runId} canceled`);
    await fetchWorkflowRunDetail(runId, true);
    host.notify();
  }

  async function deleteSelectedWorkflowRun() {
    const run = host.state.workflowRunDetail?.run;

    if (!run) {
      return;
    }

    const response = await host.ctx.runOperation(`Deleting workflow run ${run.id}`, () =>
      api.deleteWorkflowRun(run.id),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to delete workflow run");
      return;
    }

    host.ctx.setStatus(response.message || `Workflow run ${run.id} deleted`);
    await fetchRecentWorkflowRuns();
    host.state.selectedWorkflowRunId = null;
    host.state.workflowRunDetail = null;
    host.notify();
  }

  async function deleteWorkflowRunById(runId: string) {
    const response = await host.ctx.runOperation(`Deleting workflow run ${runId}`, () =>
      api.deleteWorkflowRun(runId),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to delete workflow run");
      return;
    }

    host.ctx.setStatus(response.message || `Workflow run ${runId} deleted`);

    if (host.state.selectedWorkflowRunId === runId) {
      host.state.selectedWorkflowRunId = null;
      host.state.workflowRunDetail = null;
    }

    await fetchRecentWorkflowRuns();
    host.notify();
  }

  // delete many historical runs. Each request is independent, so a permission or transport
  // failure for one run must not prevent the operator from clearing the rest of the selection.
  async function deleteWorkflowRuns(
    runs: RunSummary[],
    options?: { confirmed?: boolean },
  ): Promise<boolean> {
    if (!runs.length) {
      return false;
    }

    if (
      !options?.confirmed &&
      !host.deps.confirm(
        `Permanently delete ${String(runs.length)} workflow run${runs.length === 1 ? "" : "s"} and all execution history?\n\nThis cannot be undone.`,
      )
    ) {
      return false;
    }

    const result = await host.ctx.runOperation(
      `Deleting ${String(runs.length)} workflow runs`,
      () =>
        runBulk(runs, async (run) => {
          const response = await api.deleteWorkflowRun(run.id);

          if (!response.success) {
            throw new Error(response.message || `Failed to delete run ${run.id}`);
          }
        }),
    );

    if (
      host.state.selectedWorkflowRunId &&
      result.succeeded.some((run) => run.id === host.state.selectedWorkflowRunId)
    ) {
      host.state.selectedWorkflowRunId = null;
      host.state.workflowRunDetail = null;
    }

    await fetchRecentWorkflowRuns();
    const text = describeBulkResult(result, "Deleted", "run");

    if (!result.failed.length) {
      host.ctx.setStatus(text);
    } else {
      // Deletes are idempotent from the operator's perspective, so retry only the failed calls.
      const retryable = result.failed.map((failure) => failure.item);
      host.ctx.setError(text, {
        label: `Retry ${String(retryable.length)} failed`,
        run: () => {
          void deleteWorkflowRuns(retryable, { confirmed: true });
        },
      });
    }

    host.notify();
    return true;
  }

  /**
   * ask the selected run to raise an interrupt.
   *
   * the web service only records the request; the VM decides on the next drive whether it can
   * be serviced, and every refusal is silent. so the status message says "recorded", not "raised" --
   * Reporting it as raised would make the UI promise something the backend does not guarantee.
   */
  async function requestSelectedRunInterrupt(
    source: string,
    payload: unknown,
    continuationId: string,
  ): Promise<boolean> {
    if (
      !host.state.workflowRunDetail ||
      !host.canRequestRunInterrupt() ||
      !host.getRequestableInterruptSources().includes(source)
    ) {
      return false;
    }

    const runId = host.state.workflowRunDetail.run.id;
    const response = await host.ctx.runOperation(
      `Requesting ${source} interrupt for workflow run ${runId}`,
      () => api.requestRunInterrupt(runId, source, payload, continuationId),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to request interrupt");
      return false;
    }

    host.ctx.setStatus(
      `Interrupt '${source}' recorded on run ${runId}; it is raised on the next drive if a handler can service it`,
    );
    await fetchWorkflowRunDetail(runId, true);
    host.notify();
    return true;
  }

  async function pauseSelectedWorkflowRun() {
    if (!host.state.workflowRunDetail || !host.canPauseWorkflowRun()) {
      return;
    }

    const runId = host.state.workflowRunDetail.run.id;
    const response = await host.ctx.runOperation(`Pausing workflow run ${runId}`, () =>
      api.pauseWorkflowRun(runId),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to pause workflow run");
      return;
    }

    host.ctx.setStatus(response.message || `Workflow run ${runId} pause requested`);
    await fetchWorkflowRunDetail(runId, true);
    host.notify();
  }

  async function resumeSelectedWorkflowRun() {
    if (!host.state.workflowRunDetail || !host.canResumeWorkflowRun()) {
      return;
    }

    const runId = host.state.workflowRunDetail.run.id;
    const response = await host.ctx.runOperation(`Resuming workflow run ${runId}`, () =>
      api.resumeWorkflowRun(runId),
    );

    if (!response.success) {
      host.ctx.setError(response.message || "Failed to resume workflow run");
      return;
    }

    host.ctx.setStatus(response.message || `Workflow run ${runId} resumed`);
    await fetchWorkflowRunDetail(runId, true);
    host.notify();
  }

  async function forceManagedWorkflowRunControl(
    action: "cancel" | "pause" | "resume" | "replay",
    override: ManagedRunOverrideOptions,
  ) {
    const runId = host.state.workflowRunDetail?.run.id;

    if (!runId) {
      return;
    }

    if (action === "replay") {
      const created = await host.ctx.runOperation(`Force replaying workflow run ${runId}`, () =>
        api.replayWorkflowRun(runId, { override }),
      );
      host.ctx.setStatus(`Emergency replay started as run ${created.id}`);
      await fetchWorkflowRunDetail(runId, true);
      await fetchRecentWorkflowRuns();
      host.notify();
      return;
    }

    const invoke =
      action === "cancel"
        ? api.cancelWorkflowRun
        : action === "pause"
          ? api.pauseWorkflowRun
          : api.resumeWorkflowRun;
    const response = await host.ctx.runOperation(`Force ${action} workflow run ${runId}`, () =>
      invoke(runId, override),
    );

    if (!response.success) {
      host.ctx.setError(response.message || `Failed to force ${action} workflow run`);
      return;
    }

    host.ctx.setStatus(response.message || `Emergency ${action} applied to workflow run ${runId}`);
    await fetchWorkflowRunDetail(runId, true);
    host.notify();
  }

  async function replaySelectedWorkflowRun(runId?: string, fromStepId?: string) {
    const targetId = runId ?? host.state.workflowRunDetail?.run.id;

    if (!targetId) {
      return;
    }

    const label = fromStepId
      ? `Replaying workflow run ${targetId} from step ${fromStepId}`
      : `Replaying workflow run ${targetId}`;
    const created = await host.ctx
      .runOperation(label, () => api.replayWorkflowRun(targetId, { fromStepId }))
      .catch((error: unknown) => {
        host.ctx.setError(errorMessage(error));
        return null;
      });

    if (!created?.id) {
      host.ctx.setError("Failed to start replay");
      return;
    }

    host.ctx.setStatus(`Replay started as run ${created.id}`);
    openRunInTab(created.id);
    activateRunTab(created.id);
    await fetchWorkflowRunDetail(created.id);
    const replayWorkflowId = host.getWorkflowRunWorkflow()?.id;

    if (host.isDebugRun() && replayWorkflowId) {
      await applyDebugPreset(replayWorkflowId);
    }

    await fetchRecentWorkflowRuns();
    host.ctx.activeTab = "Runs";
    return created.id;
    host.notify();
  }

  async function renameSelectedWorkflowRun(runId: string, name: string | null) {
    if (!runId) {
      return;
    }

    const response = await host.ctx
      .runOperation(`Renaming run ${runId}`, () => api.renameWorkflowRun(runId, name))
      .catch((error: unknown) => {
        host.ctx.setError(errorMessage(error));
        return null;
      });

    if (!response) {
      return;
    }

    host.ctx.setStatus(response.message || `Run renamed`);
    await fetchRecentWorkflowRuns();

    if (host.state.workflowRunDetail?.run.id === runId) {
      await fetchWorkflowRunDetail(runId, true);
    }

    host.notify();
  }

  async function fetchWorkflowRunsForSelected(workflowId: string) {
    console.info("[command-center] refreshing workflow runs", { workflowId });
    // resolve before touching host.state: a concurrent notify() elsewhere can swap the state
    // object out from under a `host.state.x = await ...` assignment (the getter reads the object
    // before the await resolves), silently dropping the write onto a detached copy.
    const runs = (await host.ctx
      .runOperation("Loading workflow runs", () => api.fetchWorkflowRuns(workflowId))
      .catch(() => [])) as RunSummary[];
    host.state.workflowRuns = mergeById(host.state.workflowRuns, runs);

    if (!host.state.workflowRuns.some((run) => run.id === host.state.selectedWorkflowRunId)) {
      host.state.selectedWorkflowRunId = host.state.workflowRuns[0]?.id ?? null;
    }

    host.notify();
  }

  let recentRunsRequest = 0;
  let requestScope = 0;

  async function fetchRecentWorkflowRuns(options?: { background?: boolean }) {
    const request = ++recentRunsRequest;
    console.info("[command-center] refreshing recent workflow runs");
    // background refreshes (poll/event-driven) run silently so the table updates in place instead of
    // dimming; user-initiated refreshes keep the loading indicator.
    const runs = (await host.ctx
      .runOperation("Loading workflow runs", () => api.fetchWorkflowRuns(), {
        silent: options?.background,
        retryable: true,
      })
      .catch(() => [])) as RunSummary[];

    if (request !== recentRunsRequest) {
      return;
    }

    host.state.workflowRuns = mergeById(host.state.workflowRuns, runs);
    const previousRunId = host.state.selectedWorkflowRunId;

    if (host.state.selectedWorkflowRunId === null && host.state.workflowRuns.length > 0) {
      const first = host.state.workflowRuns[0]?.id ?? null;

      if (first) {
        openRunInTab(first);
        activateRunTab(first);
      }
    }

    const currentRunId = host.state.selectedWorkflowRunId;

    if (
      currentRunId !== null &&
      (!host.state.workflowRunDetail || previousRunId !== currentRunId)
    ) {
      await fetchWorkflowRunDetail(currentRunId, true);
    }

    host.notify();
  }

  // coalesce event-driven recent-runs refetches: a burst of workflow_run_changed events (many node
  // transitions on one run) collapses into a single trailing fetch, and a fetch that arrives mid-flight
  // re-arms once so the final state is never missed. manual refresh, tab activation, and the fallback
  // poll still call fetchRecentWorkflowRuns directly for an immediate refresh.
  let recentRunsRefreshTimer: ReturnType<typeof setTimeout> | null = null;
  let recentRunsRefreshing = false;
  let recentRunsRefreshQueued = false;

  async function runCoalescedRecentRunsRefresh() {
    if (recentRunsRefreshing) {
      recentRunsRefreshQueued = true;
      return;
    }

    recentRunsRefreshing = true;
    const scope = requestScope;

    try {
      await fetchRecentWorkflowRuns({ background: true });
    } finally {
      if (scope === requestScope) {
        recentRunsRefreshing = false;

        if (recentRunsRefreshQueued) {
          recentRunsRefreshQueued = false;
          scheduleRecentWorkflowRunsRefresh();
        }
      }
    }
  }

  function scheduleRecentWorkflowRunsRefresh() {
    if (recentRunsRefreshTimer) {
      host.deps.timers.clearTimeout(recentRunsRefreshTimer);
    }

    recentRunsRefreshTimer = host.deps.timers.setTimeout(() => {
      recentRunsRefreshTimer = null;
      void runCoalescedRecentRunsRefresh();
    }, RECENT_RUNS_REFRESH_DEBOUNCE_MS);
  }

  // event-stream-driven detail refresh: trailing debounce + in-flight re-arm so a burst of
  // workflow_run_changed (drive + worker Running + chunks + terminal) collapses to one fetch of the
  // latest state. manual/user actions still call fetchWorkflowRunDetail directly.
  const detailRefreshTimers = new Map<string, ReturnType<typeof setTimeout>>();
  const detailRefreshing = new Set<string>();
  const detailRefreshQueued = new Set<string>();
  const detailRequests = new Map<string, Promise<void>>();

  function clearRunRequests() {
    requestScope++;
    recentRunsRequest++;

    if (recentRunsRefreshTimer) {
      host.deps.timers.clearTimeout(recentRunsRefreshTimer);
      recentRunsRefreshTimer = null;
    }

    for (const timer of detailRefreshTimers.values()) {
      host.deps.timers.clearTimeout(timer);
    }

    detailRefreshTimers.clear();
    detailRefreshQueued.clear();
    detailRequests.clear();
    detailRefreshing.clear();
    recentRunsRefreshing = false;
    recentRunsRefreshQueued = false;
    internal.latestWorkflowRunHttpRequest.clear();
    internal.latestWorkflowRunPushVersion.clear();
  }

  async function runCoalescedDetailRefresh(runId: string) {
    if (detailRefreshing.has(runId)) {
      detailRefreshQueued.add(runId);
      return;
    }

    detailRefreshing.add(runId);
    const scope = requestScope;

    try {
      await fetchWorkflowRunDetail(runId, true);
    } finally {
      if (scope === requestScope) {
        detailRefreshing.delete(runId);

        if (detailRefreshQueued.has(runId)) {
          detailRefreshQueued.delete(runId);
          scheduleWorkflowRunDetailRefresh(runId);
        }
      }
    }
  }

  function scheduleWorkflowRunDetailRefresh(runId: string) {
    if (!runId) {
      return;
    }

    const existing = detailRefreshTimers.get(runId);

    if (existing) {
      host.deps.timers.clearTimeout(existing);
    }

    detailRefreshTimers.set(
      runId,
      host.deps.timers.setTimeout(() => {
        detailRefreshTimers.delete(runId);
        void runCoalescedDetailRefresh(runId);
      }, WORKFLOW_RUN_DETAIL_REFRESH_DEBOUNCE_MS),
    );
  }

  async function selectWorkflowRun(run: RunSummary) {
    openRunInTab(run.id);
    activateRunTab(run.id);
    return fetchWorkflowRunDetail(run.id);
  }

  function openRunInTab(runId: string) {
    if (!runId) {
      return;
    }

    const ids = host.state.openRunIds;

    if (!ids.includes(runId)) {
      // Cap the tab count by evicting the oldest non-active tab.
      if (ids.length >= MAX_OPEN_RUN_TABS) {
        const victim = ids.find((id) => id !== host.state.selectedWorkflowRunId);

        if (victim) {
          closeRunTab(victim);
        }
      }

      host.state.openRunIds = [...host.state.openRunIds, runId];
    }

    if (!internal.runDetailById.has(runId)) {
      internal.runDetailById.set(runId, null);
    }

    host.notify();
  }

  function activateRunTab(runId: string) {
    if (!runId) {
      return;
    }

    if (!host.state.openRunIds.includes(runId)) {
      openRunInTab(runId);
    }

    host.state.selectedWorkflowRunId = runId;
    const tabDetail = internal.runDetailById.get(runId) ?? null;
    host.state.workflowRunDetail = tabDetail;
    host.state.workflowNodeDetailExtra = "";
    host.state.selectedWorkflowRunNodeId = tabDetail?.timeline[0]?.node_id ?? "";

    if (tabDetail) {
      void syncWorkflowRunGatesForDetail(tabDetail);
    } else {
      clearWorkflowRunGates();
    }

    if (!internal.runDetailById.get(runId)) {
      void fetchWorkflowRunDetail(runId, true);
    }

    host.notify();
  }

  function closeRunTab(runId: string) {
    const ids = host.state.openRunIds;
    const index = ids.indexOf(runId);

    if (index === -1) {
      return;
    }

    const next = [...ids.slice(0, index), ...ids.slice(index + 1)];
    host.state.openRunIds = next;
    internal.runDetailById.delete(runId);
    internal.latestWorkflowRunPushVersion.delete(runId);
    internal.latestWorkflowRunHttpRequest.delete(runId);
    detailRequests.delete(runId);
    const timer = detailRefreshTimers.get(runId);

    if (timer) {
      host.deps.timers.clearTimeout(timer);
      detailRefreshTimers.delete(runId);
    }

    detailRefreshQueued.delete(runId);

    if (host.state.selectedWorkflowRunId === runId) {
      const replacement = next[Math.min(index, next.length - 1)] ?? null;

      if (replacement) {
        activateRunTab(replacement);
      } else {
        host.state.selectedWorkflowRunId = null;
        host.state.workflowRunDetail = null;
        host.state.selectedWorkflowRunNodeId = "";
        clearWorkflowRunGates();
      }
    }

    host.notify();
  }

  async function fetchWorkflowRunDetail(workflowRunId: string, silent = false) {
    const pending = detailRequests.get(workflowRunId);

    if (pending) {
      return pending;
    }

    const requestStartedVersion = ++internal.nextWorkflowRunDetailVersion;
    const requestId = ++internal.nextWorkflowRunHttpRequestId;
    internal.latestWorkflowRunHttpRequest.set(workflowRunId, requestId);
    const request = (async () => {
      const detail = silent
        ? await api.fetchWorkflowRun(workflowRunId).catch(() => null)
        : await host.ctx
            .runOperation("Loading workflow run", () => api.fetchWorkflowRun(workflowRunId))
            .catch(() => null);

      if (detail) {
        applyWorkflowRunDetail(detail, { source: "http", requestStartedVersion, requestId });
      }
    })();
    detailRequests.set(workflowRunId, request);

    try {
      await request;
    } finally {
      if (detailRequests.get(workflowRunId) === request) {
        detailRequests.delete(workflowRunId);
      }
    }
  }

  function setWorkflowRunDetail(detail: WorkflowRunDetail | null) {
    if (detail) {
      const previous = internal.runDetailById.get(detail.run.id) ?? null;
      // `/ws/workflow-runs/:id` deliberately carries a lightweight run envelope. Do not let that
      // status push erase VM history returned by an HTTP detail refresh.

      if (
        previous &&
        detail.timeline.length === 0 &&
        detail.continuations.length === 0 &&
        detail.effects.length === 0 &&
        detail.journal.length === 0 &&
        detail.cursors.length === 0 &&
        detail.effect_output.length === 0
      ) {
        detail = {
          ...previous,
          ...detail,
          ai_usage: detail.ai_usage ?? previous.ai_usage,
          run: {
            ...previous.run,
            ...detail.run,
            workflow_snapshot: detail.run.workflow_snapshot ?? previous.run.workflow_snapshot,
          },
          timeline: previous.timeline,
          continuations: previous.continuations,
          effects: previous.effects,
          journal: previous.journal,
          cursors: previous.cursors,
          effect_output: previous.effect_output,
        };
      }

      internal.latestWorkflowRunPushVersion.set(
        detail.run.id,
        ++internal.nextWorkflowRunDetailVersion,
      );
    }

    applyWorkflowRunDetail(detail, { source: "ws" });
  }

  function selectWorkflowRunNode(nodeId: string) {
    host.state.selectedWorkflowRunNodeId = nodeId;
    syncSelectedWorkflowEffect(host.state.workflowRunDetail);
    host.notify();
  }

  function clearWorkflowRunGates() {
    host.state.workflowRunGates = [];
    host.state.workflowRunGateRunId = null;
    host.state.workflowRunGateFingerprint = "";
    host.notify();
  }

  function workflowRunGateIds(detail: WorkflowRunDetail | null): string[] {
    if (!detail) {
      return [];
    }

    const ids = detail.timeline
      .map((node) => node.state?.gate_id)
      .filter((value): value is string => typeof value === "string" && value.length > 0);
    return [...new Set(ids)].sort();
  }

  function workflowRunGateFingerprintForDetail(detail: WorkflowRunDetail | null): string {
    return workflowRunGateIds(detail).join(",");
  }

  async function refreshWorkflowRunGates(runId: string, force = false) {
    const activeDetail =
      runId === host.state.workflowRunDetail?.run.id
        ? host.state.workflowRunDetail
        : (internal.runDetailById.get(runId) ?? null);
    const fingerprint = workflowRunGateFingerprintForDetail(activeDetail);

    if (
      !force &&
      host.state.workflowRunGateRunId === runId &&
      host.state.workflowRunGateFingerprint === fingerprint
    ) {
      return;
    }

    const requestId = ++internal.nextWorkflowRunGateRequestId;
    const vmGates = (activeDetail?.effects ?? []).flatMap((effect) => {
      if (!isRecord(effect.request) || effect.request.type !== "gate") {
        return [];
      }

      const node = activeDetail?.timeline.find(
        (candidate) => workflowEffectId(candidate) === effect.id,
      );

      if (!node) {
        return [];
      }

      return [
        {
          id: effect.id,
          workflow_run_id: runId,
          node_id: node.node_id,
          kind: typeof effect.request.kind === "string" ? effect.request.kind : "manual",
          status: effect.status === "requested" ? "pending" : effect.status,
          label: typeof effect.request.label === "string" ? effect.request.label : null,
          condition: effect.request.condition,
          metadata: isRecord(effect.request.metadata) ? effect.request.metadata : {},
        },
      ];
    });
    const gates = vmGates.length > 0 ? vmGates : await api.fetchGates(runId).catch(() => null);

    if (requestId !== internal.nextWorkflowRunGateRequestId) {
      return;
    }

    if (
      host.state.selectedWorkflowRunId !== runId &&
      host.state.workflowRunDetail?.run.id !== runId
    ) {
      return;
    }

    host.state.workflowRunGates = asArray(gates).filter(isRecord) as unknown as GateRecord[];
    host.state.workflowRunGateRunId = runId;
    host.state.workflowRunGateFingerprint = fingerprint;
    host.notify();
  }

  async function syncWorkflowRunGatesForDetail(detail: WorkflowRunDetail | null, force = false) {
    if (!detail) {
      clearWorkflowRunGates();
      return;
    }

    await refreshWorkflowRunGates(detail.run.id, force);
  }

  async function resolveWorkflowRunGate(gateId: string, action: "open" | "close", reason?: string) {
    const runId = host.state.workflowRunDetail?.run.id ?? host.state.selectedWorkflowRunId;

    if (!runId) {
      host.ctx.setError("No workflow run selected");
      return;
    }

    const trimmed = reason?.trim() ? reason.trim() : undefined;
    const vmEffect = host.state.workflowRunDetail?.effects?.find((effect) => effect.id === gateId);
    const response = await host.ctx.runOperation(
      action === "open" ? "Opening gate" : "Closing gate",
      () =>
        vmEffect
          ? api.settleWorkflowEffect(
              gateId,
              "succeeded",
              { open: action === "open", reason: trimmed ?? null },
              trimmed ?? `Gate ${action === "open" ? "opened" : "closed"}`,
            )
          : action === "open"
            ? api.openGate(gateId, trimmed)
            : api.closeGate(gateId, trimmed),
    );
    host.ctx.setStatus(response.message || `Gate ${action === "open" ? "opened" : "closed"}`);
    await Promise.all([fetchWorkflowRunDetail(runId, true), refreshWorkflowRunGates(runId, true)]);
    host.notify();
  }

  // keep the runs-list row in sync with a freshly streamed detail so the table reflects status,
  // timing, and output changes immediately, without waiting on a separate recent-runs refetch.
  function syncRunSummaryRow(run: RunSummary) {
    const index = host.state.workflowRuns.findIndex((entry) => entry.id === run.id);

    if (index === -1) {
      return;
    }

    const next = host.state.workflowRuns.slice();
    next[index] = {
      ...next[index],
      status: run.status,
      started_at: run.started_at,
      finished_at: run.finished_at,
      output_json: run.output_json,
      message: run.message,
    };
    host.state.workflowRuns = next;
  }

  function applyWorkflowRunDetail(
    detail: WorkflowRunDetail | null,
    metadata:
      { source: "http"; requestStartedVersion: number; requestId: number } | { source: "ws" } = {
      source: "ws",
    },
  ) {
    if (detail && metadata.source === "http") {
      const latestPushVersion = internal.latestWorkflowRunPushVersion.get(detail.run.id) ?? 0;
      const latestRequestId = internal.latestWorkflowRunHttpRequest.get(detail.run.id) ?? 0;

      if (
        latestPushVersion > metadata.requestStartedVersion ||
        latestRequestId !== metadata.requestId
      ) {
        console.info("[command-center] dropped stale workflow run detail", {
          runId: detail.run.id,
        });
        return;
      }
    }

    if (detail) {
      internal.runDetailById.set(detail.run.id, detail);
      syncRunSummaryRow(detail.run);

      if (!host.state.openRunIds.includes(detail.run.id)) {
        host.state.openRunIds = [...host.state.openRunIds, detail.run.id].slice(-MAX_OPEN_RUN_TABS);
      }

      host.state.selectedWorkflowRunId ??= detail.run.id;
    }

    const isActiveRun = detail ? detail.run.id === host.state.selectedWorkflowRunId : true;

    if (isActiveRun) {
      host.state.workflowRunDetail = detail;
      host.state.workflowNodeDetailExtra = "";

      if (!detail?.timeline.some((node) => node.node_id === host.state.selectedWorkflowRunNodeId)) {
        host.state.selectedWorkflowRunNodeId = detail?.timeline[0]?.node_id ?? "";
      }

      syncSelectedWorkflowEffect(detail);

      if (detail) {
        void syncWorkflowRunGatesForDetail(detail);
      } else {
        clearWorkflowRunGates();
      }
    }

    if (detail) {
      const hasWaiting = detail.timeline.some(
        (n) => n.status === "waiting" || n.status === "approval_required" || n.status === "pending",
      );

      if (hasWaiting) {
        host.deps.refreshResources();
      }
    }

    host.notify();
  }

  function updateSelectedWorkflowNodeDetail(): Promise<void> {
    host.state.workflowNodeDetailExtra = "";
    syncSelectedWorkflowEffect(host.state.workflowRunDetail);
    host.notify();
    return Promise.resolve();
  }

  /**
   * `selectedWorkflowTimelineEntryId` predates durable effects, but downstream output/artifact calls
   * now correctly expect an effect id. Prefer the selected projected row over a live cursor: a
   * cursor advances after settlement, whereas the effect row retains the step that emitted logs.
   */
  function selectedEffectForNode(
    detail: WorkflowRunDetail | null,
    nodeId: string,
  ): WorkflowEffect | null {
    if (!detail || !nodeId) {
      return null;
    }

    const projectedEffectId = [...detail.timeline]
      .reverse()
      .filter((node) => node.node_id === nodeId)
      .map(workflowEffectId)
      .find((effectId): effectId is string => effectId !== null);

    if (projectedEffectId) {
      return detail.effects?.find((effect) => effect.id === projectedEffectId) ?? null;
    }

    const effectProjectedByServer = [...(detail.effects ?? [])]
      .reverse()
      .find((effect) => effect.node_id === nodeId);

    if (effectProjectedByServer) {
      return effectProjectedByServer;
    }

    const cursor = detail.cursors?.find((candidate) => candidate.node_id === nodeId);
    const continuation = detail.continuations?.find(
      (candidate) => candidate.id === cursor?.continuation_id,
    );

    return continuation?.awaiting_effect_id
      ? (detail.effects?.find((effect) => effect.id === continuation.awaiting_effect_id) ?? null)
      : null;
  }

  function syncSelectedWorkflowEffect(detail: WorkflowRunDetail | null) {
    const nodeId = host.state.selectedWorkflowRunNodeId || host.state.selectedStepId;
    host.state.selectedWorkflowTimelineEntryId = selectedEffectForNode(detail, nodeId)?.id ?? null;
  }

  // cancel many runs. terminal runs are dropped rather than sent — cancelling a finished run is a
  // guaranteed failure that would only pollute the outcome.
  async function cancelWorkflowRuns(runs: RunSummary[]) {
    const cancellable = runs.filter((run) => isActiveRunStatus(run.status));

    if (!cancellable.length) {
      host.ctx.setError("None of the selected runs are still active.");
      return;
    }

    const result = await host.ctx.runOperation(
      `Canceling ${String(cancellable.length)} workflow runs`,
      () =>
        runBulk(cancellable, async (run) => {
          const response = await api.cancelWorkflowRun(run.id);

          if (!response.success) {
            throw new Error(response.message || `Failed to cancel run ${run.id}`);
          }
        }),
    );

    await fetchRecentWorkflowRuns();

    if (host.state.selectedWorkflowRunId) {
      await fetchWorkflowRunDetail(host.state.selectedWorkflowRunId, true);
    }

    const text = describeBulkResult(result, "Canceled", "run");

    if (!result.failed.length) {
      host.ctx.setStatus(text);
    } else {
      // cancel is idempotent, so retrying only the failures is safe.
      const retryable = result.failed.map((failure) => failure.item);
      host.ctx.setError(text, {
        label: `Retry ${String(retryable.length)} failed`,
        run: () => {
          void cancelWorkflowRuns(retryable);
        },
      });
    }

    host.notify();
  }

  // replay many runs, each starting a fresh run from the beginning.
  //
  // deliberately offers no retry affordance: a replay creates a run, and a failure that surfaced
  // after the run was created would double-start it on retry. the user re-selects instead.
  async function replayWorkflowRuns(runs: RunSummary[]) {
    if (!runs.length) {
      return;
    }

    const result = await host.ctx.runOperation(
      `Replaying ${String(runs.length)} workflow runs`,
      () =>
        runBulk(
          runs,
          async (run) => {
            const created = await api.replayWorkflowRun(run.id, {});

            if (!created.id) {
              throw new Error(`Replay of run ${run.id} returned no run id`);
            }
          },
          // replays are new work, not a status flip: keep the fan-out narrow so a large selection
          // does not stampede the action queue.
          { concurrency: 2 },
        ),
    );

    await fetchRecentWorkflowRuns();
    const text = describeBulkResult(result, "Replayed", "run");

    if (result.failed.length) {
      host.ctx.setError(text);
    } else {
      host.ctx.setStatus(text);
    }

    host.ctx.activeTab = "Runs";
    host.notify();
  }

  return {
    ...watchService,
    getTransition,
    setTransition,
    runSelectedWorkflow,
    runSelectedWorkflowDebug,
    closeRunInput,
    confirmRunInput,
    launchWorkflowRun,
    stepSelectedWorkflowRun,
    continueSelectedWorkflowRun,
    toggleBreakpoint,
    clearBreakpoints,
    setPauseOnFailure,
    runToNode,
    selectCursor,
    cancelSelectedWorkflowRun,
    deleteSelectedWorkflowRun,
    deleteWorkflowRunById,
    deleteWorkflowRuns,
    requestSelectedRunInterrupt,
    pauseSelectedWorkflowRun,
    resumeSelectedWorkflowRun,
    forceManagedWorkflowRunControl,
    replaySelectedWorkflowRun,
    renameSelectedWorkflowRun,
    cancelWorkflowRuns,
    replayWorkflowRuns,
    fetchWorkflowRunsForSelected,
    fetchRecentWorkflowRuns,
    scheduleRecentWorkflowRunsRefresh,
    scheduleWorkflowRunDetailRefresh,
    selectWorkflowRun,
    clearRunRequests,
    openRunInTab,
    activateRunTab,
    closeRunTab,
    fetchWorkflowRunDetail,
    setWorkflowRunDetail,
    selectWorkflowRunNode,
    clearWorkflowRunGates,
    workflowRunGateIds,
    workflowRunGateFingerprintForDetail,
    refreshWorkflowRunGates,
    syncWorkflowRunGatesForDetail,
    resolveWorkflowRunGate,
    applyWorkflowRunDetail,
    updateSelectedWorkflowNodeDetail,
  };
}
