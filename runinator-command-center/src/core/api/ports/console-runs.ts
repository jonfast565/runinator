import type * as Api from "../commandCenterApi";
export { defaultApi } from "./default";

export type ConsoleRunsApi = Pick<
  typeof Api,
  | "cancelWorkflowRun"
  | "fetchWorkflowEffectOutput"
  | "fetchWorkflowRun"
  | "fetchWorkflowRunEffectArtifacts"
  | "fetchWorkflowRuns"
  | "pauseWorkflowRun"
  | "renameWorkflowRun"
  | "replayWorkflowRun"
  | "fetchReplayPlan"
  | "resumeWorkflowRun"
  | "fetchWorkflows"
  | "fetchPipelines"
>;
