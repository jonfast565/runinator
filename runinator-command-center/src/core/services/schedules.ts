import { errorMessage } from "../utils/format";
import { defaultApi, type SchedulesApi } from "../api/ports/schedules";

import type {
  CalendarScope,
  FreezeWindow,
  NewFreezeWindow,
  ScheduleEntry,
  ScheduleSpec,
} from "../domain/models";
import { applyDeclarationEdit, withSchedule } from "../utils/schedule-entries";
import { createStore } from "./event-bus";
import type { AppService } from "./app";

export interface SchedulesState {
  freezeWindows: FreezeWindow[];
  activeOnly: boolean;
  schedules: ScheduleEntry[];
  scope: CalendarScope;
}

export interface ScheduleEdit {
  schedule: ScheduleSpec;
  enabled: boolean;
}

export function createSchedulesService(app: AppService, api: SchedulesApi = defaultApi) {
  let refreshRevision = 0;
  let scheduleRevision = 0;
  const store = createStore<SchedulesState>({
    freezeWindows: [],
    activeOnly: false,
    schedules: [],
    scope: "user",
  });

  // a declared schedule lives in the workflow's source: rewrite that declaration and save through
  // the source path, which re-materializes the trigger. patching the row would be reverted.
  async function saveDeclaredSchedule(entry: ScheduleEntry, edit: ScheduleEdit) {
    const index = entry.declaration_index;

    if (entry.owner.kind !== "workflow" || index == null) {
      throw new Error("Edit this schedule in its workflow source.");
    }

    const workflow = await api.fetchWorkflow(entry.owner.trigger.workflow_id);

    if (!applyDeclarationEdit(workflow.definition, index, edit.schedule, edit.enabled)) {
      throw new Error("The workflow source no longer declares this schedule; refresh and retry.");
    }

    const source = await api.decompileToRexRap(workflow);
    await api.saveWorkflowRexRap({
      source,
      enabled: workflow.enabled,
      workflow_id: workflow.id,
      triggers: [],
    });
  }

  async function persistSchedule(entry: ScheduleEntry, edit: ScheduleEdit) {
    if (entry.owner.kind === "pipeline") {
      const trigger = entry.owner.trigger;
      await api.savePipelineTrigger(
        {
          ...trigger,
          enabled: edit.enabled,
          configuration: withSchedule(trigger.configuration, edit.schedule),
        },
        false,
      );
      return;
    }

    if (entry.declared_in_source) {
      await saveDeclaredSchedule(entry, edit);
      return;
    }

    const trigger = entry.owner.trigger;
    await api.saveWorkflowTrigger(
      {
        ...trigger,
        enabled: edit.enabled,
        configuration: withSchedule(trigger.configuration, edit.schedule),
      },
      false,
    );
  }

  // a window covering right now, which is what makes a quiet schedule explainable.
  function activeCount(): number {
    const now = Date.now();

    return store
      .getState()
      .freezeWindows.filter(
        (window) =>
          window.enabled && Date.parse(window.starts_at) <= now && Date.parse(window.ends_at) > now,
      ).length;
  }

  const service = {
    ...store,
    activeCount,
    setActiveOnly(value: boolean) {
      refreshRevision += 1;
      store.setState((state) => ({ ...state, activeOnly: value }));
    },
    setScope(scope: CalendarScope) {
      scheduleRevision += 1;
      store.setState((state) => ({ ...state, scope }));
    },
    async refreshSchedules(orgId?: string | null) {
      const revision = ++scheduleRevision;
      const { scope } = store.getState();
      const schedules = await app
        .runOperation("Loading schedules", () => api.fetchSchedules(scope, orgId), {
          retryable: true,
        })
        .catch(() => null);

      if (revision !== scheduleRevision || schedules === null) {
        return;
      }

      store.setState((state) => ({ ...state, schedules }));
    },
    async saveSchedule(entry: ScheduleEntry, edit: ScheduleEdit, orgId?: string | null) {
      try {
        await app.runOperation("Saving schedule", () => persistSchedule(entry, edit));
      } catch (error: unknown) {
        app.setError(errorMessage(error));

        return false;
      }

      await service.refreshSchedules(orgId);

      return true;
    },
    async refreshFreezeWindows() {
      const revision = ++refreshRevision;
      const { activeOnly } = store.getState();
      const freezeWindows = await app
        .runOperation("Loading freeze windows", () => api.fetchFreezeWindows(activeOnly), {
          retryable: true,
        })
        .catch(() => []);

      if (revision !== refreshRevision) {
        return;
      }

      store.setState((state) => ({ ...state, freezeWindows }));
    },
    async saveFreezeWindow(window: NewFreezeWindow, windowId?: string) {
      // an inverted or empty range is rejected by the backend; surfacing that is the whole value
      // here, since a window that silently freezes nothing is only discovered during the freeze.
      try {
        await app.runOperation("Saving freeze window", () =>
          windowId ? api.updateFreezeWindow(windowId, window) : api.createFreezeWindow(window),
        );
      } catch (error: unknown) {
        app.setError(errorMessage(error));

        return false;
      }

      await service.refreshFreezeWindows();

      return true;
    },
    async removeFreezeWindow(windowId: string) {
      try {
        await app.runOperation("Deleting freeze window", () => api.deleteFreezeWindow(windowId));
      } catch (error: unknown) {
        app.setError(errorMessage(error));

        return false;
      }

      await service.refreshFreezeWindows();

      return true;
    },
  };

  return service;
}

export type SchedulesService = ReturnType<typeof createSchedulesService>;
