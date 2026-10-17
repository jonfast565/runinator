import { describe, expect, it } from "vitest";

import type { WorkflowEffect, WorkflowJournalRecord, WorkflowRunDetail } from "../../domain/models";
import { vmTimelineEntries } from "../vm-timeline-events";

const RUN_ID = "run-1";
const CONTINUATION_ID = "continuation-1";

function journal(sequence: number, entry: Record<string, unknown>): WorkflowJournalRecord {
  return {
    version: 1,
    id: `journal-${String(sequence)}`,
    workflow_run_id: RUN_ID,
    sequence,
    continuation_id: CONTINUATION_ID,
    effect_id: typeof entry.effect_id === "string" ? entry.effect_id : null,
    entry: { continuation_id: CONTINUATION_ID, ...entry },
    created_at: 1_700_000_000 + sequence,
  };
}

function effect(id: string, nodeId: string, sequence: number, status: string): WorkflowEffect {
  return {
    version: 1,
    id,
    workflow_run_id: RUN_ID,
    continuation_id: CONTINUATION_ID,
    sequence,
    attempt: 0,
    node_id: nodeId,
    request: {},
    status,
    created_at: 1_700_000_000,
    updated_at: 1_700_000_000,
  };
}

describe("vmTimelineEntries", () => {
  it("orders each effect after the node visit that requested it", () => {
    // effect sequences count per continuation (0, 1) while journal sequences span the whole run,
    // so ordering by the effect's own sequence would put a failed effect before its node visit.
    const detail: Omit<WorkflowRunDetail, "timeline"> = {
      run: {
        id: RUN_ID,
        workflow_id: "workflow-1",
        status: "failed",
        created_at: "",
        started_at: null,
        finished_at: "",
      },
      continuations: [],
      cursors: [],
      effect_output: [],
      effects: [
        effect("effect-ok", "ok", 0, "succeeded"),
        effect("effect-broken", "broken", 1, "failed"),
      ],
      journal: [
        journal(1, { type: "node_entered", node_id: "start" }),
        journal(2, { type: "node_entered", node_id: "ok" }),
        journal(3, { type: "effect_requested", effect_id: "effect-ok" }),
        journal(4, { type: "effect_settled", effect_id: "effect-ok", status: "succeeded" }),
        journal(5, { type: "node_entered", node_id: "broken" }),
        journal(6, { type: "effect_requested", effect_id: "effect-broken" }),
        journal(7, { type: "effect_settled", effect_id: "effect-broken", status: "failed" }),
        journal(8, { type: "failed", message: "exit code 3" }),
      ],
    };

    const entries = vmTimelineEntries(detail);
    const broken = entries.filter((entry) => entry.node_id === "broken");

    expect(entries.map((entry) => entry.id)).toEqual([
      "journal-1",
      "journal-2",
      "effect-ok",
      "journal-5",
      "effect-broken",
    ]);
    expect(broken.at(-1)?.status).toBe("failed");
  });
});
