import type { WorkflowTimelineEntry } from "../domain/models";

/** First valid execution timestamp, falling back to creation time. */
export function timelineStartMs(entry: WorkflowTimelineEntry): number | null {
  for (const value of [entry.started_at, entry.created_at]) {
    if (typeof value !== "string") {
      continue;
    }

    const timestamp = Date.parse(value);

    if (Number.isFinite(timestamp)) {
      return timestamp;
    }
  }

  return null;
}

function sequence(entry: WorkflowTimelineEntry): number | null {
  const value = entry.state?.timeline_sequence;
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** Ascending execution order, with unknown timestamps last and a stable ID fallback. */
export function compareTimelineEntries(
  left: WorkflowTimelineEntry,
  right: WorkflowTimelineEntry,
): number {
  const leftTime = timelineStartMs(left);
  const rightTime = timelineStartMs(right);

  if (leftTime !== null && rightTime !== null && leftTime !== rightTime) {
    return leftTime - rightTime;
  }

  if ((leftTime !== null) !== (rightTime !== null)) {
    return leftTime !== null ? -1 : 1;
  }

  const leftSequence = sequence(left);
  const rightSequence = sequence(right);

  if (leftSequence !== null && rightSequence !== null && leftSequence !== rightSequence) {
    return leftSequence - rightSequence;
  }

  if ((leftSequence !== null) !== (rightSequence !== null)) {
    return leftSequence !== null ? -1 : 1;
  }

  return left.id < right.id ? -1 : left.id > right.id ? 1 : 0;
}
