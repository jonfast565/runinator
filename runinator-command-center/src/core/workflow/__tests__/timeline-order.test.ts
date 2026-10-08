import { expect, it } from "vitest";
import type { WorkflowTimelineEntry } from "../../domain/models";
import { compareTimelineEntries, timelineStartMs } from "../timeline-order";

function entry(id: string, partial: Partial<WorkflowTimelineEntry> = {}): WorkflowTimelineEntry {
  return {
    id,
    workflow_run_id: "run",
    node_id: id,
    attempt: 1,
    status: "succeeded",
    parameters: {},
    message: null,
    ...partial,
  };
}

it("falls back from invalid starts and sorts unknown timestamps last", () => {
  const unknown = entry("unknown", { started_at: "invalid" });
  const known = entry("known", { started_at: "invalid", created_at: "2026-01-01T00:00:00Z" });
  expect(timelineStartMs(known)).toBe(Date.parse(known.created_at!));
  expect([unknown, known].sort(compareTimelineEntries)).toEqual([known, unknown]);
});

it("breaks equal sequence ties by ID and ignores nonfinite sequences", () => {
  const a = entry("a", { state: { timeline_sequence: 2 } });
  const b = entry("b", { state: { timeline_sequence: 2 } });
  const unknown = entry("c", { state: { timeline_sequence: Number.NaN } });
  expect([unknown, b, a].sort(compareTimelineEntries)).toEqual([a, b, unknown]);
  expect(compareTimelineEntries(a, a)).toBe(0);
});

it("satisfies reflexivity, antisymmetry, and transitivity", () => {
  const entries = [
    entry("a"),
    entry("b", { state: { timeline_sequence: 1 } }),
    entry("c", { state: { timeline_sequence: 1 } }),
    entry("d", { state: { timeline_sequence: Infinity } }),
    entry("e", { started_at: "2026-01-01T00:00:00Z" }),
    entry("f", { created_at: "2026-01-02T00:00:00Z" }),
  ];

  for (const a of entries) {
    expect(compareTimelineEntries(a, a)).toBe(0);

    for (const b of entries) {
      expect(
        Math.sign(compareTimelineEntries(a, b)) + Math.sign(compareTimelineEntries(b, a)),
      ).toBe(0);

      for (const c of entries) {
        if (compareTimelineEntries(a, b) <= 0 && compareTimelineEntries(b, c) <= 0) {
          expect(compareTimelineEntries(a, c)).toBeLessThanOrEqual(0);
        }
      }
    }
  }
});
