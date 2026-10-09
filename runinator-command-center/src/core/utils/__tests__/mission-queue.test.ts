import { expect, it } from "vitest";
import { matchesFilter, phaseLabel } from "../mission-queue";
import type { OrchestrationBinding } from "../../domain/models";
it("classifies mission lifecycle states without treating unknown states as completed", () => {
  for (const status of [
    "pending",
    "running",
    "waiting",
    "suspended",
    "failed",
    "terminated",
    "completed",
    "future_state",
  ]) {
    const mission = { status } as OrchestrationBinding;
    expect(matchesFilter(mission, "all")).toBe(true);
    expect(matchesFilter(mission, "active")).toBe(["pending", "running"].includes(status));
    expect(matchesFilter(mission, "attention")).toBe(
      ["waiting", "suspended", "failed", "terminated"].includes(status),
    );
    expect(matchesFilter(mission, "completed")).toBe(status === "completed");
  }
});
it("shares phase labels across the queue and selected mission", () => {
  expect(phaseLabel(null)).toBe("Preparing to start");
  expect(phaseLabel("runinator.missions.review_result")).toBe("Review Result");
});
