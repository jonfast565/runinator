import type { JsonRecord } from "../../json";
import type { RunSummary } from "../run/run-summary";
import type { WorkflowDefinition } from "./definition";
import type { WorkflowTimelineEntry } from "./timeline-entry";
import type {
  WorkflowContinuation,
  WorkflowEffect,
  WorkflowEffectOutputEvent,
  WorkflowJournalRecord,
  WorkflowVmCursor,
} from "./vm";
import type { AiUsageReport } from "../ai-usage";

export interface WorkflowRunDetail {
  run: RunSummary & {
    workflow_id: string;
    workflow_snapshot?: JsonRecord | null;
    message?: string | null;
  };
  /** View-only projection of the canonical VM records below. */
  timeline: WorkflowTimelineEntry[];
  continuations: WorkflowContinuation[];
  effects: WorkflowEffect[];
  journal: WorkflowJournalRecord[];
  cursors: WorkflowVmCursor[];
  effect_output: WorkflowEffectOutputEvent[];
  ai_usage?: AiUsageReport;
}

/** snapshot attached to a run detail, when the backend included the workflow definition. */
export function runWorkflowSnapshot(
  detail: WorkflowRunDetail | null | undefined,
): WorkflowDefinition | null {
  const snapshot = detail?.run.workflow_snapshot;
  return snapshot ? (snapshot as unknown as WorkflowDefinition) : null;
}
