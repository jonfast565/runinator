import type { WorkflowTimelineEntry } from "../domain/models";
import { workflowEffectId } from "../domain/models/workflow/timeline-entry";

export function isVmLifecycleEvent(row: WorkflowTimelineEntry): boolean {
  return typeof row.state?.vm_event_type === "string";
}

interface NodeExecutions {
  effects: Map<string, number>;
  effectExecutions: number;
  journal: Set<unknown>;
  projected: number;
}

/** Count VM attempts once per effect, while retaining journal/legacy projections. */
class TimelineExecutionCounts {
  readonly counts = new Map<string, number>();
  private readonly nodes = new Map<string, NodeExecutions>();

  add(row: WorkflowTimelineEntry): number {
    if (isVmLifecycleEvent(row)) {
      return 0;
    }

    const node = this.nodes.get(row.node_id) ?? {
      effects: new Map<string, number>(),
      effectExecutions: 0,
      journal: new Set<unknown>(),
      projected: 0,
    };
    this.nodes.set(row.node_id, node);
    const attempt = Number.isFinite(row.attempt) && row.attempt > 0 ? Math.floor(row.attempt) : 0;
    const effect = workflowEffectId(row);

    if (effect) {
      const previous = node.effects.get(effect);
      const latest = Math.max(previous ?? 0, attempt);
      node.effectExecutions += previous === undefined ? latest + 1 : latest - previous;
      node.effects.set(effect, latest);
    }

    if (row.state?.journal_entry_id != null) {
      node.journal.add(row.state.journal_entry_id);
    }

    node.projected = Math.max(node.projected, attempt || (row.status === "queued" ? 0 : 1));
    const count = node.effects.size
      ? node.effectExecutions
      : Math.max(node.journal.size, node.projected);

    if (count > 0) {
      this.counts.set(row.node_id, count);
    }

    return count;
  }
}

export function workflowRunExecutionCounts(rows: WorkflowTimelineEntry[]): Map<string, number> {
  const counts = new TimelineExecutionCounts();

  for (const row of rows) {
    counts.add(row);
  }

  return counts.counts;
}

export function timelineExecutionOrdinals(rows: WorkflowTimelineEntry[]): Map<string, number> {
  const counts = new TimelineExecutionCounts();
  const ordinals = new Map<string, number>();

  for (const row of rows) {
    const count = counts.add(row);

    if (count > 0) {
      ordinals.set(row.id, count);
    }
  }

  return ordinals;
}
