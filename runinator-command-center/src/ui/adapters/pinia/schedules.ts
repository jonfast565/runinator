import { defineStore } from "pinia";
import { computed } from "vue";
import { schedulesService } from "../../../core/services";
import type { CalendarScope, NewFreezeWindow, ScheduleEntry } from "../../../core/domain/models";
import type { ScheduleEdit } from "../../../core/services/schedules";
import { mirrorServiceState } from "./sync";

export const useSchedulesStore = defineStore("schedules", () => {
  const state = mirrorServiceState(schedulesService);

  return {
    freezeWindows: computed(() => state.value.freezeWindows),
    activeOnly: computed({
      get: () => state.value.activeOnly,
      set: (value) => {
        schedulesService.setActiveOnly(value);
      },
    }),
    schedules: computed(() => state.value.schedules),
    scope: computed({
      get: () => state.value.scope,
      set: (value: CalendarScope) => {
        schedulesService.setScope(value);
      },
    }),
    refreshSchedules: (orgId?: string | null) => schedulesService.refreshSchedules(orgId),
    saveSchedule: (entry: ScheduleEntry, edit: ScheduleEdit, orgId?: string | null) =>
      schedulesService.saveSchedule(entry, edit, orgId),
    activeCount: computed(() => schedulesService.activeCount()),
    refreshFreezeWindows: () => schedulesService.refreshFreezeWindows(),
    saveFreezeWindow: (window: NewFreezeWindow, windowId?: string) =>
      schedulesService.saveFreezeWindow(window, windowId),
    removeFreezeWindow: (windowId: string) => schedulesService.removeFreezeWindow(windowId),
  };
});
