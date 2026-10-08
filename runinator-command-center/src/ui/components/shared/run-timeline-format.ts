import type { WorkflowTimelineEntry } from "../../../core/domain/models";

import { timelineStartMs } from "../../../core/workflow/timeline-order";
export { compareTimelineEntries as compareStepsAscending } from "../../../core/workflow/timeline-order";

const FAILED_STATUSES = new Set(["failed", "timed_out"]);

const stepTimestampFormatter = new Intl.DateTimeFormat(undefined, {
  month: "short",
  day: "numeric",
  year: "numeric",
  hour: "numeric",
  minute: "2-digit",
  second: "2-digit",
  fractionalSecondDigits: 3,
});

/** The time at which this step began, or was queued when it has not started yet. */
export function stepTimestamp(node: WorkflowTimelineEntry): string {
  const value = timelineStartMs(node);

  if (value === null) {
    return "";
  }

  const timestamp = new Date(value);
  return stepTimestampFormatter.format(timestamp);
}

export function isFailedNode(node: WorkflowTimelineEntry): boolean {
  return FAILED_STATUSES.has(node.status);
}

export function timelineDotClass(status: string): string {
  const base = "relative z-[1] mt-[7px] size-[11px] rounded-full shadow-[0_0_0_2px_var(--surface)]";

  if (status === "succeeded") {
    return `${base} bg-success-fg`;
  }

  if (status === "failed" || status === "timed_out") {
    return `${base} bg-danger`;
  }

  if (status === "running" || status === "retrying") {
    return `${base} run-timeline-dot status-running bg-accent`;
  }

  if (status === "waiting" || status === "queued" || status === "debug_paused") {
    return `${base} bg-warn`;
  }

  return `${base} bg-border-strong`;
}

export interface TimelineProvenanceTag {
  id: "entered" | "effect_receipt" | "failure" | "workspace" | "vm_event";
  label: string;
  title: string;
}

/** Durable records represented by one projected timeline row. */
export function timelineProvenanceTags(node: WorkflowTimelineEntry): TimelineProvenanceTag[] {
  const tags: TimelineProvenanceTag[] = [];

  if (typeof node.state?.vm_event_type === "string") {
    const eventType = node.state.vm_event_type.replaceAll("_", " ");
    tags.push({
      id: "vm_event",
      label: eventType,
      title: `A durable ${eventType} lifecycle event recorded by the workflow VM.`,
    });
  }

  if (typeof node.state?.workspace_phase === "string") {
    tags.push({
      id: "workspace",
      label: "workspace",
      title: "A durable workspace lifecycle phase recorded by the worker.",
    });
  }

  if (typeof node.state?.node_entered_journal_id === "string") {
    tags.push({
      id: "entered",
      label: "entered",
      title: "The workflow journal recorded this node entry.",
    });
  }

  if (typeof node.state?.failure_journal_id === "string") {
    tags.push({
      id: "failure",
      label: "failure",
      title: "The workflow journal recorded this node failure.",
    });
  }

  if (typeof node.state?.effect_receipt_id === "string") {
    tags.push({
      id: "effect_receipt",
      label: "effect receipt",
      title: "A durable effect receipt recorded this execution and its result.",
    });
  }

  return tags;
}

export function previewOf(node: WorkflowTimelineEntry): string {
  const output = node.output_json;

  if (output === undefined || output === null) {
    return "";
  }

  const text = typeof output === "string" ? output : JSON.stringify(output);
  const oneLine = text.replace(/\s+/g, " ").trim();

  if (!oneLine || oneLine === "{}" || oneLine === '""') {
    return "";
  }

  return oneLine.length > 140 ? `${oneLine.slice(0, 140)}…` : oneLine;
}

export function outputText(node: WorkflowTimelineEntry): string {
  const output = node.output_json;

  if (output === undefined || output === null) {
    return "";
  }

  if (typeof output === "object" && Object.keys(output).length === 0) {
    return "";
  }

  return JSON.stringify(output, null, 2);
}

export function formatMs(ms: number): string {
  if (ms < 1000) {
    return `${String(ms)}ms`;
  }

  const seconds = ms / 1000;

  if (seconds < 60) {
    return `${seconds.toFixed(seconds < 10 ? 1 : 0)}s`;
  }

  const minutes = Math.floor(seconds / 60);
  const remSec = Math.round(seconds % 60);
  return remSec === 0 ? `${String(minutes)}m` : `${String(minutes)}m ${String(remSec)}s`;
}
