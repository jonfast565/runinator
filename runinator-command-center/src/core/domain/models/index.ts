// barrel re-export for all domain models. import from `types/models` or a specific file.

export type { JsonArray, JsonObject, JsonRecord, JsonValue } from "../json";
export type {
  ExecutionProfile,
  ExecutionProfileAgentStatus,
  ExecutionProfileCollectionStatus,
  ExecutionProfileCommand,
  ExecutionProfileInput,
  ExecutionProfileOperation,
  ExecutionProfileOperationKind,
  ExecutionProfileOperationState,
  ExecutionProfileSource,
} from "./execution-profile";
export {
  asJsonArray,
  asJsonObject,
  asJsonRecord,
  asJsonValue,
  isJsonArray,
  isJsonObject,
  isJsonRecord,
} from "../json";

export type { ArtifactIdentity, ArtifactIdentityErrors } from "./artifact/identity";
export {
  artifactIdentityError,
  artifactIdentityErrors,
  artifactIdentityPath,
  REXRAP_IDENTIFIER_PATTERN,
} from "./artifact/identity";

export type {
  PackageAlias,
  PackagePreparationObservation,
  PackageWorkerPreparation,
  PackageArtifact,
  PackageCatalogEntry,
  PackageExport,
  CodePackage,
  PackageDetail,
  PackageParameter,
  PackageResourceLimits,
  PackageResult,
  PackageRuntimeSpec,
  PackageVersion,
} from "./package";
export { packageCallPath, qualifiedPackageName, shortDigest } from "./package";
export type {
  PackageManifest,
  NewPackageExport,
  NewPackage,
  NewPackageVersion,
} from "./package/manifest";
export {
  DEFAULT_ALIAS,
  MANIFEST_FILE,
  parseManifest,
  publishRequest,
  validateManifest,
  validatePackageAlias,
} from "./package/manifest";
export type {
  ConsoleBinding,
  ConsoleCell,
  ConsoleCellKind,
  ConsoleCellStatus,
  ConsoleFunction,
  ConsoleSession,
  ConsoleSessionDetail,
  NewConsoleCell,
} from "./console";
export { CELL_SCOPE, cellBindingName, cellReference, isCellPending } from "./console";

export type { PermissionLevel, PrincipalType } from "./auth/permission";
export type { Action } from "./auth/action";
export type { User } from "./auth/user";
export type { Team } from "./auth/team";
export type { Grant } from "./auth/grant";
export type { ApiKey, CreateApiKeyResponse } from "./auth/api-key";
export type {
  AuthSessionSummary,
  ChangePasswordInput,
  CreatePersonalApiKeyInput,
  PersonalApiKeySecret,
  PersonalApiKeyScope,
  UpdateCurrentUserInput,
} from "./auth/profile-security";
export type {
  AgentEnrollmentToken,
  AgentMachineEnrollment,
  CreateAgentEnrollmentTokenInput,
  CreateAgentEnrollmentTokenResponse,
} from "./auth/agent-enrollment";

export type { WorkflowNodeKind } from "./workflow/node-kind";
export type { WorkflowNodeId, WorkflowNodeRef, WorkflowPathSegment } from "./workflow/node-ref";
export type { WorkflowConnectionHandle, WorkflowDirectTransitionKey } from "./workflow/transitions";
export type {
  WorkflowEditorEdgeData,
  WorkflowEditorEdgeKind,
  WorkflowEdgeEditorDraft,
  WorkflowEdgeEditorMatchKind,
  WorkflowEdgeLabelAnchor,
  WorkflowEdgeLabelOffset,
  WorkflowInterruptEdgeRegion,
  WorkflowEdgeSemanticOption,
  WorkflowEdgeStyle,
  WorkflowSemanticHandle,
} from "./workflow/edge";
export type {
  WorkflowInlineEditDescriptor,
  WorkflowValidationIssue,
  WorkflowValidationSeverity,
} from "./workflow/validation";
export type { WorkflowLayoutDirection, WorkflowLayoutPosition } from "./workflow/layout";
export type { WorkflowEditorNodeRecord } from "./workflow/editor-node";
export type { WorkflowDefinition } from "./workflow/definition";
export type {
  WorkflowSettingsErrors,
  WorkflowSettingsIdentity,
} from "./workflow/settings-validation";
export {
  workflowSettingsError,
  workflowSettingsErrors,
  WORKFLOW_VERSION_PATTERN,
} from "./workflow/settings-validation";
export type {
  WorkflowContinuation,
  WorkflowEffect,
  WorkflowEffectOutputEvent,
  TerminalInteraction,
  WorkflowJournalRecord,
  WorkflowVmCursor,
} from "./workflow/vm";
export { workflowInputType, workflowPath } from "./workflow/definition";
export type { RevisionSource, WorkflowRevision } from "./workflow/revision";
export { revisionAuthorLabel } from "./workflow/revision";
export type { WorkflowBundle } from "./workflow/bundle";
export type { WorkflowTrigger, WorkflowTriggerKind } from "./workflow/trigger";
export type {
  Pipeline,
  PipelineDefaults,
  PipelineFailurePolicy,
  PipelineMemberFailureMode,
  PipelineGraph,
  PipelineMember,
  PipelineLink,
  PipelineJoin,
  PipelineJoinMode,
  PipelineConcurrency,
} from "./pipeline/pipeline";
export { defaultPipelineDefaults, pipelinePath } from "./pipeline/pipeline";
export type { PipelineTrigger } from "./pipeline/pipeline-trigger";
export type { PipelineRun } from "./pipeline/pipeline-run";
export type {
  AdapterConfigurationField,
  AdapterAuthentication,
  AdapterDefinition,
  AdapterKindCatalogEntry,
  AdapterKindMetadata,
  AdapterPollStatus,
  AdapterRuntimeSummary,
  AdapterRevision,
  DeliverySemantics,
  ExternalOperation,
  ExternalOperationStatus,
  IngressAction,
  IngressLifecycle,
  IngressPolicy,
  IngressPredicate,
  IngressPredicateOperator,
  IngressRoute,
  IntentPolicy,
  OrchestrationBinding,
  OrchestrationCommand,
  OrchestrationCorrelationAlias,
  OrchestrationEpoch,
  OrchestrationEvidence,
  OrchestrationPolicy,
  OrchestrationReduction,
  OrchestrationStatus,
  BudgetPolicy,
  PhasePolicy,
  ResultMapping,
  WorkspacePolicy,
  WorkspaceLease,
} from "./orchestration/orchestration";
export type {
  PipelineRunDetail,
  PipelineMemberAttempt,
  PipelineRunEdgeState,
} from "./pipeline/pipeline-run-detail";
export { workflowEffectId, type WorkflowTimelineEntry } from "./workflow/timeline-entry";
export type { NodeTransition, NodeTransitionStat } from "./workflow/transition";
export type { WorkflowRunDetail } from "./workflow/run-detail";
export { runWorkflowSnapshot } from "./workflow/run-detail";
export type {
  AiCostSource,
  AiRateEntry,
  AiTokenUsage,
  AiUsageBreakdown,
  AiUsageRecord,
  AiUsageReport,
  AiUsageTotals,
} from "./ai-usage";
export type { SimStep, SimulationRun, WorkflowSimulateRequest } from "./workflow/simulation";
export type { WorkflowRunCreated } from "./workflow/run-created";

export type { RuninatorField, RuninatorType } from "./provider/runinator-type";
export { asRuninatorType } from "./provider/runinator-type";
export type {
  ActionMetadata,
  ActionAuthenticationAlternative,
  ActionAuthenticationMetadata,
  AgentActionMetadata,
  ActionParameterMetadata,
  ActionResultMetadata,
  CredentialInjection,
} from "./provider/action-metadata";
export type { ProviderMetadata, ProviderRuntimeMetadata } from "./provider/provider-metadata";

export type {
  EdgeTaxonomy,
  FieldLocation,
  NodeEdgeSlot,
  NodeFieldLocationBase,
  NodeFieldMetadata,
  WorkflowNodeKindMetadata,
} from "./catalog/node-kind-metadata";
export type { UiField, WorkflowTriggerKindMetadata } from "./catalog/trigger-kind-metadata";
export type { EnumCatalogMetadata, EnumOptionMetadata } from "./catalog/enum-metadata";

export type { RunSummary } from "./run/run-summary";
export type { RunChunk } from "./run/run-chunk";

export type { WorkflowEffectArtifact } from "./artifact/workflow-effect-artifact";
export type { FileDescriptor, WorkflowFile, WorkflowFileScope } from "./file";

export type { GateKind } from "./gate/gate-kind";
export type { GateRecord } from "./gate/gate-record";

export type {
  Notification,
  NotificationChannel,
  NotificationDelivery,
  NotificationDeliveryStatus,
  NotificationEvent,
  NotificationInteraction,
  NotificationInteractionAction,
  NotificationInteractionInput,
  NotificationInteractionState,
  NotificationInteractionTarget,
  NotificationPolicy,
  NotificationPolicySeverity,
  NotificationSeverity,
  NewNotificationPolicy,
} from "./notification";
export { DURATION_NOTIFICATION_EVENTS } from "./notification";

export type {
  BackfillRequest,
  BackfillResponse,
  CalendarScope,
  CalendarSubscription,
  CalendarSubscriptionSecret,
  FreezeWindow,
  NewFreezeWindow,
  ScheduleEntry,
  ScheduleRecurrence,
  ScheduledTrigger,
  ScheduleSpec,
  ScheduleWeekday,
} from "./schedule";

export type {
  RexRapCompletionItem,
  RexRapCompletionRequest,
  RexRapCompletionResponse,
  RexRapDocumentKind,
  RexRapDiagnostic,
  RexRapHoverRequest,
  RexRapHoverResponse,
  RexRapSettingRef,
} from "./rexrap/rexrap";

export type { SettingKind } from "./setting";
export type { CredentialDetail, CredentialSummary } from "./credential";
export type { TaskResponse } from "./task-response";
export type {
  IngressAdmission,
  IngressInboxEntry,
  IngressResponse,
  IngressTarget,
} from "./ingress";
export type { ServiceStatus } from "./service-status";
export type {
  AgentDirectiveKind,
  AgentDirectiveRecord,
  AgentDirectiveState,
  AgentConnectionState,
  AgentStatusReport,
  ReplicaCounts,
  ReplicaKind,
  ReplicaListResponse,
  ReplicaProviderRegistration,
  ReplicaRecord,
  ReplicaStatus,
} from "./replica";
export type {
  DevPackApplyResult,
  DevPackFile,
  DevPackInspectResult,
  DevPackTextFile,
} from "./dev-pack";

export type { ControlFrame, CursorMarker, DebugFrame } from "./workflow-state";
export {
  buildCursorMarkers,
  buildTerminalCursorMarker,
  cursorColor,
  cursorLabel,
  cursorsByNode,
  isCursorPaused,
  workflowDebugFrame,
} from "./workflow-state";
export { CURSOR_PALETTE } from "./workflow-state";

export * from "./workspaces";
