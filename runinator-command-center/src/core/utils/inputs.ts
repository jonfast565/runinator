import { normalizeStatus } from "./status";
import type { WorkflowTimelineEntry } from "../domain/models";

export function isInputWaitingStatus(status: unknown): boolean {
  return ["waiting", "input_required", "pending"].includes(normalizeStatus(status));
}

export function inputValueFromNodeRun(nodeRun: WorkflowTimelineEntry): unknown {
  return nodeRun.output_json ?? nodeRun.state?.input ?? null;
}
