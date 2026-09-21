import type {
  GateRecord,
  JsonRecord,
  RunSummary,
  WorkflowDefinition,
  WorkflowLayoutDirection,
  WorkflowRunDetail,
  WorkflowTrigger,
} from "../../domain/models";
import { emptyWorkflowHeader } from "../../workflow/header-metadata";
import type { WorkflowHeader } from "../../workflow/header-metadata";
import {
  createStepEditorState,
  emptyWorkflowTriggerDraft,
  newWorkflowDraft,
} from "../../workflow/editor-defaults";

export type StepEditorState = ReturnType<typeof createStepEditorState>;

/** A one-shot viewport request consumed by the editable workflow canvas. */
export interface WorkflowCanvasFocusRequest {
  nodeIds: string[];
  requestId: number;
}

export interface WorkflowServicesState {
  workflows: WorkflowDefinition[];
  selectedWorkflowId: string | null;
  workflowDraft: WorkflowDefinition;
  workflowJson: string;
  workflowRexRap: string;
  workflowRexRapError: string;
  workflowSettingsOpen: boolean;
  runInputOpen: boolean;
  runInputDraft: JsonRecord;
  runInputDebug: boolean;
  workflowTriggers: WorkflowTrigger[];
  triggerEditorOpen: boolean;
  triggerEditorCreating: boolean;
  triggerEditorError: string;
  triggerDraft: WorkflowTrigger;
  triggerJson: { configuration: string; metadata: string };
  workflowEditorMode: "graph" | "json" | "rexrap";
  workflowLayoutDirection: WorkflowLayoutDirection;
  workflowCanvasFocus: WorkflowCanvasFocusRequest;
  workflowInspectorMode: "step" | "header" | "interrupts" | "rexrap";
  /** working copy of the four workflow-level header declarations; applied back on every commit. */
  headerDraft: WorkflowHeader;
  stepEditorOpen: boolean;
  stepEditorCreating: boolean;
  stepEditorCreatedNodeId: string;
  stepEditorError: string;
  stepEditor: StepEditorState;
  workflowRuns: RunSummary[];
  workflowLayoutVersion: number;
  selectedWorkflowRunId: string | null;
  workflowRunDetail: WorkflowRunDetail | null;
  openRunIds: string[];
  workflowRunGates: GateRecord[];
  workflowRunGateRunId: string | null;
  workflowRunGateFingerprint: string;
  workflowNodeDetailExtra: string;
  selectedStepId: string;
  inlineEditNodeId: string;
  selectedGraphEdgeId: string;
  selectedWorkflowRunNodeId: string;
  /**
   * which thread of control the debugger controls act on. empty means "whichever is parked",
   * matching how the backend resolves an omitted cursor.
   */
  selectedCursorId: string;
  selectedWorkflowTimelineEntryId: string | null;
  isDirty: boolean;
  watchExpressionsByWorkflowId: Record<string, string[]>;
}

export interface WorkflowServicesInternal {
  runDetailById: Map<string, WorkflowRunDetail | null>;
  latestWorkflowRunPushVersion: Map<string, number>;
  latestWorkflowRunHttpRequest: Map<string, number>;
  nextWorkflowRunDetailVersion: number;
  nextWorkflowRunHttpRequestId: number;
  nextWorkflowRunGateRequestId: number;
  workflowRexRapSyncTimer: ReturnType<typeof setTimeout> | null;
  workflowJsonWriteReleaseTimer: ReturnType<typeof setTimeout> | null;
  workflowRexRapWriteReleaseTimer: ReturnType<typeof setTimeout> | null;
  stepEditorApplyTimer: ReturnType<typeof setTimeout> | null;
  workflowJsonWriteGuard: boolean;
  workflowRexRapWriteGuard: boolean;
  stepEditorHydrating: boolean;
  stepEditorBaselineDefinition: JsonRecord | null;
}

export function createWorkflowServicesInternal(): WorkflowServicesInternal {
  return {
    runDetailById: new Map(),
    latestWorkflowRunPushVersion: new Map(),
    latestWorkflowRunHttpRequest: new Map(),
    nextWorkflowRunDetailVersion: 0,
    nextWorkflowRunHttpRequestId: 0,
    nextWorkflowRunGateRequestId: 0,
    workflowRexRapSyncTimer: null,
    workflowJsonWriteReleaseTimer: null,
    workflowRexRapWriteReleaseTimer: null,
    stepEditorApplyTimer: null,
    workflowJsonWriteGuard: false,
    workflowRexRapWriteGuard: false,
    stepEditorHydrating: false,
    stepEditorBaselineDefinition: null,
  };
}

export function createWorkflowServicesState(): WorkflowServicesState {
  return {
    workflows: [],
    selectedWorkflowId: null,
    workflowDraft: newWorkflowDraft(),
    workflowJson: "{}",
    workflowRexRap: "",
    workflowRexRapError: "",
    workflowSettingsOpen: false,
    runInputOpen: false,
    runInputDraft: {},
    runInputDebug: false,
    workflowTriggers: [],
    triggerEditorOpen: false,
    triggerEditorCreating: false,
    triggerEditorError: "",
    triggerDraft: emptyWorkflowTriggerDraft("", "cron"),
    triggerJson: { configuration: "{}", metadata: "{}" },
    workflowEditorMode: "graph",
    workflowLayoutDirection: "horizontal",
    workflowCanvasFocus: { nodeIds: [], requestId: 0 },
    workflowInspectorMode: "step",
    headerDraft: emptyWorkflowHeader(),
    stepEditorOpen: false,
    stepEditorCreating: false,
    stepEditorCreatedNodeId: "",
    stepEditorError: "",
    stepEditor: createStepEditorState(),
    workflowRuns: [],
    workflowLayoutVersion: 0,
    selectedWorkflowRunId: null,
    workflowRunDetail: null,
    openRunIds: [],
    workflowRunGates: [],
    workflowRunGateRunId: null,
    workflowRunGateFingerprint: "",
    workflowNodeDetailExtra: "",
    selectedStepId: "",
    inlineEditNodeId: "",
    selectedGraphEdgeId: "",
    selectedWorkflowRunNodeId: "",
    selectedCursorId: "",
    selectedWorkflowTimelineEntryId: null,
    isDirty: false,
    watchExpressionsByWorkflowId: {},
  };
}
