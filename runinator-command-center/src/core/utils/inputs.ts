import type { WorkflowTimelineEntry } from "../domain/models";
import { displayValue } from "./values";

export function isInputWaitingStatus(status: unknown): boolean {
  return ["waiting", "input_required", "pending"].includes(normalizeStatus(status));
}

export function inputValueFromNodeRun(nodeRun: WorkflowTimelineEntry): unknown {
  return nodeRun.output_json ?? nodeRun.state?.input ?? null;
}

function normalizeStatus(status: unknown): string {
  return displayValue(status).trim().toLowerCase().replaceAll("-", "_");
}
