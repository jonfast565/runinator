import { expect, it } from "vitest";
import { timelineExecutionOrdinals, workflowRunExecutionCounts } from "../execution-counts";
import type { WorkflowTimelineEntry } from "../../domain/models";

function row(
  id: string,
  attempt: number,
  state: WorkflowTimelineEntry["state"],
): WorkflowTimelineEntry {
  return {
    id,
    node_id: "step",
    workflow_run_id: "run",
    attempt,
    state,
    status: "succeeded",
    parameters: {},
    message: null,
  };
}

it("shares retry counts between the graph and timeline without adding attempt ordinals", () => {
  const rows = [
    row("initial", 0, { effect_id: "effect" }),
    row("retry1", 1, { effect_id: "effect" }),
    row("retry2", 2, { effect_id: "effect" }),
    row("retry3", 3, { effect_id: "effect" }),
    row("replay", 3, { effect_id: "effect" }),
  ];
  expect(workflowRunExecutionCounts(rows).get("step")).toBe(4);
  expect([...timelineExecutionOrdinals(rows).values()]).toEqual([1, 2, 3, 4, 4]);
  rows.push(row("next-effect", 0, { effect_id: "next" }));
  expect(workflowRunExecutionCounts(rows).get("step")).toBe(5);
  expect(timelineExecutionOrdinals(rows).get("next-effect")).toBe(5);
});
it("counts distinct journal visits and excludes future lifecycle mechanics", () => {
  const rows = [
    row("first", 0, { journal_entry_id: "entry" }),
    row("replay", 0, { journal_entry_id: "entry" }),
    row("second", 0, { journal_entry_id: "other" }),
    row("future", 100, { vm_event_type: "future_mechanic" }),
  ];
  expect(workflowRunExecutionCounts(rows).get("step")).toBe(2);
  expect(timelineExecutionOrdinals(rows).has("future")).toBe(false);
});
