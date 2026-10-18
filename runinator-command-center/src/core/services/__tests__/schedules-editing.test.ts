import { describe, expect, it, vi } from "vitest";
import { createSchedulesService } from "../schedules";
import type { SchedulesApi } from "../../api/ports/schedules";
import type { ScheduleEntry, ScheduleSpec, WorkflowDefinition } from "../../domain/models";
import type { AppService } from "../app";

const errors: string[] = [];
const app = {
  runOperation: <T>(_label: string, run: () => Promise<T>) => run(),
  setError: (message: string) => {
    errors.push(message);
  },
} as unknown as AppService;

const weekly: ScheduleSpec = {
  recurrence: { kind: "rrule", rule: "FREQ=WEEKLY", dtstart: "2026-10-19T09:00:00Z" },
  timezone: "Europe/London",
  duration_seconds: 0,
};

function fakeApi(workflow?: WorkflowDefinition) {
  return {
    fetchSchedules: vi.fn(async () => []),
    fetchWorkflow: vi.fn(async () => structuredClone(workflow)),
    decompileToRexRap: vi.fn(async () => "workflow source"),
    saveWorkflowRexRap: vi.fn(async () => ({ workflows: [], triggers: [] })),
    saveWorkflowTrigger: vi.fn(async (trigger) => trigger),
    savePipelineTrigger: vi.fn(async (trigger) => trigger),
  } as unknown as SchedulesApi;
}

function workflowEntry(overrides: Partial<ScheduleEntry> = {}): ScheduleEntry {
  return {
    owner: {
      kind: "workflow",
      trigger: {
        id: "trigger-1",
        workflow_id: "workflow-1",
        kind: "cron",
        enabled: true,
        configuration: { cron: "0 9 * * *", parameters: {} },
        next_execution: null,
        blackout_start: null,
        blackout_end: null,
        metadata: { managed_by: "rexrap", declaration_index: 0 },
      },
    },
    owner_name: "nightly",
    schedule: {
      recurrence: { kind: "cron", expression: "0 9 * * *" },
      timezone: "UTC",
      duration_seconds: 0,
    },
    exclusions: [],
    declared_in_source: true,
    declaration_index: 0,
    ...overrides,
  };
}

describe("schedules service editing", () => {
  it("saves a source-declared schedule through the workflow source, not the trigger row", async () => {
    const workflow = {
      id: "workflow-1",
      name: "nightly",
      version: "1.0.0",
      enabled: true,
      input_type: {},
      definition: { metadata: { triggers: [{ kind: "cron", cron: "0 9 * * *" }] } },
    } as WorkflowDefinition;
    const api = fakeApi(workflow);
    const service = createSchedulesService(app, api);

    expect(await service.saveSchedule(workflowEntry(), { schedule: weekly, enabled: false })).toBe(
      true,
    );

    const decompiled = vi.mocked(api.decompileToRexRap).mock.calls[0]![0] as WorkflowDefinition;
    expect(decompiled.definition.metadata).toEqual({
      triggers: [{ kind: "cron", schedule: weekly, enabled: false }],
    });
    expect(api.saveWorkflowRexRap).toHaveBeenCalledWith({
      source: "workflow source",
      enabled: true,
      workflow_id: "workflow-1",
      triggers: [],
    });
    expect(api.saveWorkflowTrigger).not.toHaveBeenCalled();
  });

  it("patches a manually added workflow trigger directly", async () => {
    const api = fakeApi();
    const service = createSchedulesService(app, api);
    const entry = workflowEntry({ declared_in_source: false, declaration_index: null });

    await service.saveSchedule(entry, { schedule: weekly, enabled: true });

    expect(api.saveWorkflowTrigger).toHaveBeenCalledWith(
      expect.objectContaining({
        id: "trigger-1",
        enabled: true,
        configuration: { parameters: {}, schedule: weekly },
      }),
      false,
    );
    expect(api.saveWorkflowRexRap).not.toHaveBeenCalled();
  });

  it("patches pipeline triggers, whose source renders from the row", async () => {
    const api = fakeApi();
    const service = createSchedulesService(app, api);
    const entry: ScheduleEntry = {
      ...workflowEntry({ declared_in_source: false, declaration_index: null }),
      owner: {
        kind: "pipeline",
        trigger: {
          id: "pipeline-trigger-1",
          pipeline_id: "pipeline-1",
          kind: "cron",
          enabled: true,
          configuration: { cron: "0 9 * * *" },
          next_execution: null,
          blackout_start: null,
          blackout_end: null,
          metadata: {},
        },
      },
    };

    await service.saveSchedule(entry, { schedule: weekly, enabled: false });

    expect(api.savePipelineTrigger).toHaveBeenCalledWith(
      expect.objectContaining({ id: "pipeline-trigger-1", enabled: false }),
      false,
    );
  });

  it("refuses a declared schedule whose declaration could not be resolved", async () => {
    errors.length = 0;
    const api = fakeApi();
    const service = createSchedulesService(app, api);

    expect(
      await service.saveSchedule(workflowEntry({ declaration_index: null }), {
        schedule: weekly,
        enabled: true,
      }),
    ).toBe(false);
    expect(errors.at(-1)).toContain("workflow source");
    expect(api.saveWorkflowTrigger).not.toHaveBeenCalled();
  });
});
