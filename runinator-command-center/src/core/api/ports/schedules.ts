import type * as Api from "../commandCenterApi";
export { defaultApi } from "./default";

export type SchedulesApi = Pick<
  typeof Api,
  | "createFreezeWindow"
  | "decompileToRexRap"
  | "deleteFreezeWindow"
  | "fetchFreezeWindows"
  | "fetchSchedules"
  | "fetchWorkflow"
  | "savePipelineTrigger"
  | "saveWorkflowRexRap"
  | "saveWorkflowTrigger"
  | "updateFreezeWindow"
>;
