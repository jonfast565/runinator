import { describe, expect, it } from "vitest";
import type { ScheduleEntry, ScheduleSpec } from "../../domain/models";
import {
  applyDeclarationEdit,
  scheduleEditTarget,
  schedulesToCsv,
  withSchedule,
} from "../schedule-entries";

const utcCron: ScheduleSpec = {
  recurrence: { kind: "cron", expression: "0 9 * * *" },
  timezone: "UTC",
  duration_seconds: 0,
};

const weekdays: ScheduleSpec = {
  recurrence: { kind: "weekdays", days: ["monday", "friday"], hour: 6, minute: 30, second: 0 },
  timezone: "America/Chicago",
  duration_seconds: 0,
};

function entry(overrides: Partial<ScheduleEntry> = {}): ScheduleEntry {
  return {
    owner: {
      kind: "workflow",
      trigger: {
        id: "trigger-1",
        workflow_id: "workflow-1",
        kind: "cron",
        enabled: true,
        configuration: { cron: "0 9 * * *" },
        next_execution: "2026-10-19T09:00:00Z",
        blackout_start: null,
        blackout_end: null,
        metadata: {},
      },
    },
    owner_name: "Nightly, report",
    namespace: "ops",
    schedule: utcCron,
    exclusions: [],
    declared_in_source: false,
    ...overrides,
  };
}

describe("withSchedule", () => {
  it("keeps a plain UTC cron in the compact cron form", () => {
    expect(withSchedule({ schedule: weekdays, parameters: { a: 1 } }, utcCron)).toEqual({
      cron: "0 9 * * *",
      parameters: { a: 1 },
    });
  });

  it("writes anything richer as a portable schedule", () => {
    expect(withSchedule({ cron: "0 9 * * *" }, weekdays)).toEqual({ schedule: weekdays });
  });
});

describe("applyDeclarationEdit", () => {
  it("rewrites only the addressed cron declaration", () => {
    const definition = {
      metadata: {
        triggers: [
          { kind: "chained", target_workflow: "next" },
          { kind: "cron", cron: "0 1 * * *", enabled: true },
        ],
      },
    };

    expect(applyDeclarationEdit(definition, 1, weekdays, false)).toBe(true);
    expect(definition.metadata.triggers).toEqual([
      { kind: "chained", target_workflow: "next" },
      { kind: "cron", schedule: weekdays, enabled: false },
    ]);
  });

  it("refuses a declaration that is missing or not a cron", () => {
    const definition = { metadata: { triggers: [{ kind: "chained" }] } };

    expect(applyDeclarationEdit(definition, 0, utcCron, true)).toBe(false);
    expect(applyDeclarationEdit(definition, 3, utcCron, true)).toBe(false);
    expect(applyDeclarationEdit({}, 0, utcCron, true)).toBe(false);
  });
});

describe("scheduleEditTarget", () => {
  it("routes edits by where the schedule is owned", () => {
    expect(scheduleEditTarget(entry())).toBe("row");
    expect(scheduleEditTarget(entry({ declared_in_source: true, declaration_index: 0 }))).toBe(
      "source",
    );
    expect(scheduleEditTarget(entry({ declared_in_source: true }))).toBe("unavailable");
  });
});

describe("schedulesToCsv", () => {
  it("writes a header and quotes cells that need it", () => {
    const lines = schedulesToCsv([entry()]).trimEnd().split("\r\n");

    expect(lines[0]).toBe(
      "type,name,path,enabled,schedule,recurrence,expression,timezone,next_run,source,trigger_id",
    );
    expect(lines[1]).toMatch(/^workflow,"Nightly, report","ops.Nightly, report",true,/);
    expect(lines[1]).toContain(",cron,0 9 * * *,UTC,2026-10-19T09:00:00Z,manual,trigger-1");
  });
});
