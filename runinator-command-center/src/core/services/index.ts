import { createAppService } from "./app";
import { createAuthService } from "./auth";
import { createConsoleService } from "./console";
import { createConsoleTerminalService } from "./console-terminal";
import { createPackagesService } from "./packages";
import { createGatesService } from "./gates";
import { createResourcesService } from "./resources";
import { createNotificationsService } from "./notifications";
import { createSchedulesService } from "./schedules";
import { createSecretsService } from "./secrets";
import { bindProviderScope, createProvidersService } from "./providers";
import { createCatalogMetadataService } from "./catalogMetadata";
import { createOrgsService } from "./orgs";
import { createAdminSettingsService } from "./admin-settings";
import { createDisplayPreferencesService } from "./display-preferences";
import { createPermissionsService } from "./permissions";
import { createWorkflowServices } from "./workflows";
import { createRexRapLanguageService } from "./rexrap-language";
import { createExpressionService } from "./expression";
import { createAuditLogService } from "./audit-log";
import { createDeadLettersService } from "./dead-letters";
import { createReplicaSamplesService } from "./replica-samples";
import { createDevPackService } from "./dev-pack";
import { createOrgAdminService } from "./org-admin";
import { createOrgResourcesService } from "./org-resources";
import { createWorkflowSharingService } from "./workflow-sharing";
import { createWorkflowRevisionsService } from "./workflow-revisions";
import { createWorkflowRunExtrasService } from "./workflow-run-extras";
import { createNodePoolsService } from "./node-pools";
import { createSupervisorService } from "./supervisor";
import { createAgentEnrollmentService } from "./agent-enrollment";
import { createAgentDirectivesService } from "./agent-directives";
import { createProfileSecurityService } from "./profile-security";
import { createExecutionProfilesService } from "./execution-profiles";

export {
  fetchMissionPipelines,
  fetchMissionDetail,
  fetchMissions,
  isMission,
  isMissionPipeline,
  sendMissionIntent,
  sendMissionSteering,
  startMission,
} from "./missions";
export type { MissionEffectActivity, StartMissionInput } from "./missions";
export type {
  MissionInputFieldDraft,
  MissionInputKind,
  MissionAgentRuntime,
  MissionPhaseDraft,
  MissionPresetId,
  MissionRecipeDraft,
  MissionRouteMode,
  QuickTaskKind,
} from "./mission-recipes";
export {
  missionRecipeFromPipeline,
  missionRecipePreset,
  quickTaskRecipe,
  saveMissionRecipe,
  switchMissionAgentRuntime,
  validateMissionRecipe,
} from "./mission-recipes";
export {
  applyPreset,
  classifyOrchestrationSetup,
  compileOrchestrationSetup,
  defaultSetupDraft,
  draftFromPipeline,
  mergeSetupMetadata,
  setupBehaviorSummary,
} from "./orchestration-setup";
export {
  derivePhasePolicyProfiles,
  expandPhasePolicyProfiles,
  loadPhasePolicyProfiles,
  phasePolicyProfilesMetadata,
  resultMappingKeys,
} from "./orchestration-phase-profiles";
export type {
  PhasePolicyProfiles,
  PhaseProfileAssignment,
  ResultMappingKey,
  ResultMappingProfile,
  WorkspacePolicyProfile,
} from "./orchestration-phase-profiles";
export type {
  ActiveEventBehavior,
  CompiledOrchestrationSetup,
  OrchestrationPhaseDraft,
  OrchestrationSetupDraft,
  OrchestrationSetupPreset,
  TerminalEventBehavior,
} from "./orchestration-setup";

export const appService = createAppService();
export const authService = createAuthService();
export const profileSecurityService = createProfileSecurityService(appService, authService);
export const resourcesService = createResourcesService(appService);
export const consoleService = createConsoleService(appService);
export const consoleTerminalService = createConsoleTerminalService(consoleService);
export const providersService = createProvidersService();
bindProviderScope(appService, providersService);
export const packagesService = createPackagesService(appService, undefined, () =>
  providersService.fetchProviders(),
);
export const gatesService = createGatesService(appService);
export const notificationsService = createNotificationsService(appService);
export const schedulesService = createSchedulesService(appService);
export const secretsService = createSecretsService(appService);
export const catalogMetadataService = createCatalogMetadataService();
export const orgsService = createOrgsService(appService, authService);
export const adminSettingsService = createAdminSettingsService(appService);
export const displayPreferencesService = createDisplayPreferencesService();
export const permissionsService = createPermissionsService(appService);

export const workflowServices = createWorkflowServices({
  app: appService,
  getProviders: () => providersService.getState().providers,
  getNodeKinds: () => catalogMetadataService.getState().nodeKinds,
  getTriggerKinds: () => catalogMetadataService.getState().triggerKinds,
  refreshResources: () => {
    void resourcesService.refreshResources();
  },
});
export const workflowCatalogService = workflowServices.catalog;
export const workflowEditorService = workflowServices.editor;
export const workflowRunService = workflowServices.runs;
export const rexrapLanguageService = createRexRapLanguageService(
  appService,
  undefined,
  () => providersService.getState().packageVersions,
);
export const expressionService = createExpressionService(appService);
export const auditLogService = createAuditLogService(appService);
export const deadLettersService = createDeadLettersService(appService);
export const replicaSamplesService = createReplicaSamplesService(appService);
export const devPackService = createDevPackService(appService);
export const orgAdminService = createOrgAdminService(appService);
export const orgResourcesService = createOrgResourcesService(appService);
export const workflowSharingService = createWorkflowSharingService(appService);
export const workflowRevisionsService = createWorkflowRevisionsService(appService);
export const workflowRunExtrasService = createWorkflowRunExtrasService(appService);
export const nodePoolsService = createNodePoolsService(appService);
export const supervisorService = createSupervisorService();
export const agentEnrollmentService = createAgentEnrollmentService(appService);
export const agentDirectivesService = createAgentDirectivesService(appService);
export const executionProfilesService = createExecutionProfilesService(appService);

export type { AppService } from "./app";
export type { AuthService } from "./auth";
export type { ProfileSecurityService } from "./profile-security";
export type { ExecutionProfilesService } from "./execution-profiles";
export type { ResourcesService } from "./resources";
export type { ConsoleService } from "./console";
export type { PackagesService } from "./packages";
export type { GatesService } from "./gates";
export type { NotificationsService } from "./notifications";
export type { SchedulesService } from "./schedules";
export type { SecretsService } from "./secrets";
export type { ProvidersService } from "./providers";
export type { OrgsService } from "./orgs";
export type { AdminSettingsService } from "./admin-settings";
export type { DisplayPreferencesService } from "./display-preferences";
export type { PermissionsService } from "./permissions";
export type { WorkflowServices } from "./workflows";
export type { WorkflowServiceDeps } from "./workflows/host";
export type { WorkflowRunExtrasService } from "./workflow-run-extras";
export type {
  NodePoolsService,
  NodeBackendInfo,
  ProvisionedGroup,
  ScaleNodesRequest,
} from "./node-pools";
export type { SupervisorService, SupervisorStatus } from "./supervisor";
export type { AgentEnrollmentService } from "./agent-enrollment";
export type { AgentDirectivesService } from "./agent-directives";
export type { RexRapLanguageService } from "./rexrap-language";
export type { ExpressionService } from "./expression";
export type { AuditLogService } from "./audit-log";
export type { DeadLettersService } from "./dead-letters";
export type { ReplicaSamplesService, ReplicaSample, ReplicaSampleSeries } from "./replica-samples";
export type { DevPackService } from "./dev-pack";
export type {
  OrgAdminService,
  OrgMembership,
  OrgRole,
  Organization,
  Team,
  User,
} from "./org-admin";
export type {
  OrgResourcesService,
  OrgQuota,
  OrgResourceGroup,
  OrgUsage,
  RateCard,
  AiRateEntry,
} from "./org-resources";
export type { WorkflowSharingService } from "./workflow-sharing";
export type { WorkflowRevisionsService } from "./workflow-revisions";

import { createWorkspacesService } from "./workspaces";
export const workspacesService = createWorkspacesService();
