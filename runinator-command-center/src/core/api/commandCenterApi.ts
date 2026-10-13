import { defaultCommandSession, createCommandSession, type CommandSession } from "./runtime";

import { reviewReplayPlan } from "./replayReview";

import type { ReplayPlan, WorkflowContractImpact } from "../domain/models/workflow/replay";

import { defaultHttpRuntime, createHttpRuntime, type HttpRuntime } from "./httpRuntime";

import { workflowEffectArtifacts } from "../domain/models/artifact/workflow-effect-artifact";

import { vmTimelineEntries } from "../workflow/vm-timeline-events";

import type {
  JsonRecord,
  JsonValue,
  ApiKey,
  AuthSessionSummary,
  ChangePasswordInput,
  CreatePersonalApiKeyInput,
  PersonalApiKeySecret,
  PersonalApiKeyScope,
  UpdateCurrentUserInput,
  AgentEnrollmentToken,
  AgentMachineEnrollment,
  AgentDirectiveKind,
  AgentDirectiveRecord,
  CreateAgentEnrollmentTokenInput,
  CreateAgentEnrollmentTokenResponse,
  CreateApiKeyResponse,
  ConsoleCell,
  ConsoleSession,
  ConsoleSessionDetail,
  CredentialSummary,
  CredentialDetail,
  PackageArtifact,
  PackageCatalogEntry,
  PackageWorkerPreparation,
  CodePackage,
  PackageDetail,
  PackageVersion,
  PackageManifest,
  NewPackageVersion,
  DevPackApplyResult,
  BackfillRequest,
  BackfillResponse,
  CalendarScope,
  CalendarSubscriptionSecret,
  DevPackInspectResult,
  DevPackTextFile,
  FreezeWindow,
  GateRecord,
  Grant,
  NodeTransition,
  NodeTransitionStat,
  NewFreezeWindow,
  NewNotificationPolicy,
  Notification,
  NotificationDelivery,
  NotificationPolicy,
  PermissionLevel,
  PrincipalType,
  ProviderMetadata,
  WorkflowNodeKindMetadata,
  WorkflowTriggerKindMetadata,
  EnumCatalogMetadata,
  ReplicaListResponse,
  ReplicaProviderRegistration,
  ReplicaRecord,
  RunSummary,
  SettingKind,
  ServiceStatus,
  TaskResponse,
  Team,
  User,
  RexRapCompletionRequest,
  RexRapCompletionResponse,
  RexRapDocumentKind,
  RexRapDiagnostic,
  RexRapHoverRequest,
  RexRapHoverResponse,
  WorkflowBundle,
  WorkflowDefinition,
  WorkflowRevision,
  WorkflowRunCreated,
  WorkflowFile,
  WorkflowRunDetail,
  WorkflowTimelineEntry,
  WorkflowContinuation,
  WorkflowEffect,
  WorkflowEffectOutputEvent,
  WorkflowJournalRecord,
  WorkflowVmCursor,
  WorkflowSimulateRequest,
  WorkflowTrigger,
  SimulationRun,
  Pipeline,
  PipelineMemberAttempt,
  PipelineRun,
  PipelineRunDetail,
  PipelineTrigger,
  IngressAdmission,
  IngressInboxEntry,
  AiRateEntry,
  AiUsageReport,
} from "../domain/models";

export interface ScopeRefInput {
  kind: "platform" | "organization" | "team" | "user";
  id?: string | null;
}

export interface WorkflowRexRapSaveRequest {
  source: string;
  enabled: boolean;
  workflow_id?: string | null;
  triggers?: WorkflowTrigger[];
}

export interface ForeignLanguageRuntimeConfig {
  image: string;
  prepare: string[][];
  environment?: Record<string, string>;
  toolchain?: {
    executable: string;
    build_args: string[];
    run_args: string[];
  };
  limits?: {
    memory_mb: number;
    cpu_millis: number;
    pids: number;
    tmpfs_mb: number;
    max_output_bytes: number;
  };
}

export interface AuthConfigResponse {
  enabled: boolean;
}

export type OperatingProfile = "personal" | "team" | "distributed";

export type RuntimeCapability =
  | "identity_management"
  | "organizations"
  | "execution_profiles"
  | "remote_agents"
  | "replica_observation"
  | "replica_scaling"
  | "distributed_services";

export interface SystemProfileResponse {
  profile: OperatingProfile;
  topology: "embedded" | "single_node" | "distributed";
  access_mode: "local_owner" | "authenticated_multi_user";
  network_exposure: "local_only" | "networked";
  capabilities: RuntimeCapability[];
  capability_availability: CapabilityAvailability[];
  license_state: "not_required" | "missing" | "valid" | "grace" | "restricted" | "invalid";
  license_expires_at?: string;
  license_grace_ends_at?: string;
  admissions_paused: boolean;
  transition?: ProfileTransition;
}

export interface ProfileTransition {
  id: string;
  source: OperatingProfile;
  target: OperatingProfile;
  state:
    | "requested"
    | "preflight"
    | "draining"
    | "reconfiguring_edge"
    | "succeeded"
    | "failed"
    | "cancelled";
  started_at: string;
  blocker_count: number;
  message?: string;
}

export interface CapabilityAvailability {
  capability: RuntimeCapability;
  state: "enabled" | "unavailable_in_profile" | "license_required" | "temporarily_unavailable";
  reason?: string;
}

export interface ProfileTransitionPreflight {
  source: OperatingProfile;
  target: OperatingProfile;
  ready: boolean;
  active_runs: number;
  users: number;
  organizations: number;
  execution_profiles: number;
  remote_agents: number;
  effects: string[];
  blockers: string[];
}

export interface LicenseStatus {
  state: SystemProfileResponse["license_state"];
  claims?: JsonRecord;
  expires_at?: string;
  grace_ends_at?: string;
}

export interface LoginResult {
  access_token: string;
  refresh_token: string;
  expires_in: number;
  user: JsonRecord;
  assignments: JsonRecord[];
  effective_actions: string[];
}

export interface AuthSettings {
  max_refreshes: number;
}

export interface ServerSettingDefinition {
  key: string;
  section: string;
  label: string;
  description: string;
  unit: string;
  kind?: "integer" | "boolean";
  default: number;
  minimum: number;
  maximum: number;
  usual_minimum: number;
  usual_maximum: number;
}

export type ServerSettingValue = number | boolean;

export type ServerSettingsValues = Record<string, Record<string, ServerSettingValue>>;

export interface ServerSettingsResponse {
  values: ServerSettingsValues;
  catalog: ServerSettingDefinition[];
  runtime_catalog?: RuntimeSettingDefinition[];
}

export interface RuntimeSettingDefinition {
  key: string;
  section: string;
  label: string;
  description: string;
  value: string;
  source: string;
  restart_required: boolean;
  sensitive: boolean;
}

export interface CreateUserInput {
  username: string;
  password: string;
  email?: string | null;
  platform_role?: "admin" | null;
}

export interface UpdateUserInput {
  email?: string | null;
  password?: string | null;
  platform_role?: "admin" | null;
  disabled?: boolean | null;
}

export interface CreateApiKeyInput {
  name: string;
  principal_kind: "user" | "service";
  principal_id: string;
  system_role?: "engine" | "worker" | "waker" | "agent" | "replica" | null;
  org_id?: string | null;
  action_ceiling?: string[];
  expires_at?: string | null;
}

export interface UpdateApiKeyInput {
  name?: string | null;
  expires_at?: string | null;
  disabled?: boolean | null;
}

export interface BrokerMessageFilter extends Record<string, unknown> {
  adapterId?: string;
  workflowRunId?: string;
  pipelineRunId?: string;
  channel?: string;
  limit?: number;
}

export interface PipelineIngressInput {
  source: string;
  eventId: string;
  eventType: string;
  correlationKey: string;
  payload: unknown;
  provenance?: unknown;
}

export interface AdapterApplyInput {
  name: string;
  kind: string;
  kind_version: string;
  transport: "webhook" | "polling";
  configuration: unknown;
  authentication: import("../domain/models").AdapterAuthentication;
  identity_configuration: unknown;
  expected_revision?: number;
}

export interface AdapterValidationIssue {
  path: string;
  code: string;
  message: string;
  severity: "error" | "warning";
}

export interface ManagedRunOverrideOptions {
  reason: string;
  idempotencyKey: string;
}

export type WorkflowTerminalControl =
  | { type: "input"; data: string }
  | { type: "resize"; cols: number; rows: number }
  | { type: "eof" };

export interface NotificationListOptions {
  unreadOnly?: boolean;
  limit?: number;
}

export interface ReplicaSample {
  replica_id: string;
  sampled_at: string;
  cpu_percent: number;
  mem_percent: number;
  mem_used_bytes: number;
  mem_total_bytes: number;
  load_one?: number | null;
  process_cpu_percent: number;
  process_mem_bytes: number;
  net_rx_bytes_per_sec: number;
  net_tx_bytes_per_sec: number;
}

export interface ReplicaSampleSeries {
  replica_id: string;
  samples: ReplicaSample[];
}

export interface LocalRuntimeComponentSnapshot {
  id: string;
  kind: string;
  status: string;
  restarts: number;
  uptime_seconds?: number | null;
  last_error?: string | null;
}

export interface LocalRuntimeStatus {
  configured: boolean;
  path?: string;
  host_kind?: "standalone" | "supervisor";
  pid?: number;
  started_at?: string;
  updated_at?: string;
  components?: LocalRuntimeComponentSnapshot[];
  stale_seconds?: number | null;
  error?: string;
}

export type SupervisorStatus = LocalRuntimeStatus;

// --- on-demand node provisioning (standalone / supervisor / kubernetes backends) ---

export interface NodeBackendInfo {
  backend: string;
  kinds: string[];
  available: boolean;
}

export interface NodeBackendsResponse {
  backends: NodeBackendInfo[];
}

export interface ProvisionedGroup {
  backend: string;
  kind: string;
  name: string;
  desired: number;
  available: number;
  manageable: boolean;
  // smallest desired count the backend allows (a floor of one for control-plane kinds).
  min_desired?: number;
}

export interface NodeSpec {
  labels?: Record<string, string>;
  image?: string | null;
  extra_args?: string[];
  group?: string | null;
}

export interface ScaleNodesRequest {
  backend: string;
  kind: string;
  desired: number;
  spec?: NodeSpec;
}

export interface StopNodeRequest {
  backend: string;
  node_id: string;
}

// --- organizations (tenants), membership, resource allocation, and billing ---

export type OrgRole = "owner" | "admin" | "member";

export interface Organization {
  id: string;
  name: string;
  slug: string;
  disabled: boolean;
  created_at: string;
  updated_at: string;
}

export interface OrgMembershipView {
  org: Organization;
  role: OrgRole;
}

export interface OrgMembership {
  org_id: string;
  user_id: string;
  role: OrgRole;
  created_at: string;
}

export interface OrgContextResponse {
  access_token: string;
  expires_in: number;
  org: Organization;
  role: OrgRole;
}

export interface PlatformContextResponse {
  access_token: string;
  expires_in: number;
}

export interface OrgResourceGroup {
  org_id: string;
  backend: string;
  kind: string;
  desired: number;
  dedicated: boolean;
}

export interface OrgNodesResponse {
  groups: OrgResourceGroup[];
  projected_monthly_cents: number;
}

export interface OrgQuota {
  org_id: string;
  max_nodes_per_kind: Record<string, number>;
  max_monthly_cents: number;
}

export interface OrgUsage {
  org_id: string;
  since: string | null;
  node_hours: Record<string, number>;
  accrued_cents: number;
}

export interface RateEntry {
  backend: string;
  kind: string;
  hourly_cents: number;
}

export interface RateCard {
  entries: RateEntry[];
  ai_entries: AiRateEntry[];
}

export interface ScaleOrgNodesRequest {
  backend: string;
  kind: string;
  desired: number;
}

export interface ApprovalResolution {
  by?: string | null;
  message?: string | null;
  output?: unknown;
}

export interface PackImportResult {
  workflows: WorkflowBundle;
  settings: { settings: unknown[] };
  pipelines: Pipeline[];
}

export interface StarterPackSummary {
  key: string;
  name: string;
  version: number;
  state: "missing" | "installed" | "outdated";
  required_profile?: string | null;
}
export interface CommandCenterApiOptions {
  session?: CommandSession;
  http?: HttpRuntime;
  fetch?: typeof globalThis.fetch;
}

export function createCommandCenterApi(options: CommandCenterApiOptions = {}) {
  const http = options.http ?? createHttpRuntime();
  const session =
    options.session ??
    createCommandSession(() => ({
      isTauri: () => false,
      invoke: http.invokeViaHttp,
      apiBaseUrl: http.apiBaseUrl,
      wsBaseUrl: http.wsBaseUrl,
    }));
  const { command, isTauriRuntime, setUnauthorizedHandler } = session;
  const { apiBaseUrl, httpAuthToken, setHttpAuthToken } = http;
  const fetch: typeof globalThis.fetch = options.fetch ?? ((...args) => globalThis.fetch(...args));

  async function fetchIngressJson<T>(path: string, init?: RequestInit): Promise<T> {
    const token = httpAuthToken();
    const headers = new Headers(init?.headers);

    if (init?.body) {
      headers.set("content-type", "application/json");
    }

    if (token) {
      headers.set("authorization", `Bearer ${token}`);
    }

    const response = await fetch(`${apiBaseUrl()}/${path}`, {
      ...init,
      headers,
    });

    if (!response.ok) {
      const body = (await response.json().catch(() => ({}))) as { message?: string };

      throw new Error(body.message ?? `Ingress request failed (${String(response.status)})`);
    }

    return response.json() as Promise<T>;
  }

  async function fetchIngressAdmission(scope: string, correlationKey: string) {
    const query = new URLSearchParams({ scope, correlation_key: correlationKey });
    return fetchIngressJson<IngressAdmission>(`ingress/admission?${query}`);
  }

  async function fetchIngressTimeline(scope: string, correlationKey: string) {
    const query = new URLSearchParams({ scope, correlation_key: correlationKey });
    return fetchIngressJson<IngressInboxEntry[]>(`ingress/admission/events?${query}`);
  }

  async function listExternalIngressControl(params: URLSearchParams) {
    const query = params.toString();
    return fetchIngressJson<JsonRecord[]>(`ingress_control/external${query ? `?${query}` : ""}`);
  }

  async function configureExternalIngressGate(
    targetKind: "workflow" | "pipeline",
    targetId: string,
    mode: "disabled" | "paused" | "review",
  ) {
    return fetchIngressJson<JsonRecord>(`ingress_control/targets/${targetKind}/${targetId}/gate`, {
      method: "PUT",
      body: JSON.stringify({ mode }),
    });
  }

  async function approveExternalIngress(id: string) {
    return fetchIngressJson<JsonRecord>(`ingress_control/external/${id}/approve`, {
      method: "POST",
    });
  }

  async function dropExternalIngress(id: string) {
    return fetchIngressJson<JsonRecord>(`ingress_control/external/${id}/drop`, { method: "POST" });
  }

  async function releaseExternalIngress(targetKind: "workflow" | "pipeline", targetId: string) {
    return fetchIngressJson<JsonRecord[]>(
      `ingress_control/targets/${targetKind}/${targetId}/release`,
      {
        method: "POST",
      },
    );
  }

  async function listBrokerIngressControl(params: URLSearchParams) {
    const query = params.toString();
    return fetchIngressJson<JsonRecord[]>(`ingress_control/broker${query ? `?${query}` : ""}`);
  }

  async function fetchBrokerIngressSession(scope: ScopeRefInput) {
    const params = new URLSearchParams({ scope_kind: scope.kind });

    if (scope.id) {
      params.set("scope_id", scope.id);
    }

    return fetchIngressJson<JsonRecord>(`ingress_control/broker/session?${params}`);
  }

  async function configureBrokerIngressSession(
    scope: ScopeRefInput,
    mode: "off" | "observe" | "hold_orchestration_nudges",
  ) {
    return fetchIngressJson<JsonRecord>("ingress_control/broker/session", {
      method: "PUT",
      body: JSON.stringify({ scope, mode }),
    });
  }

  async function renewBrokerIngressSession(scope: ScopeRefInput) {
    return fetchIngressJson<JsonRecord>("ingress_control/broker/session/heartbeat", {
      method: "POST",
      body: JSON.stringify({ scope }),
    });
  }

  async function approveBrokerIngress(id: string) {
    return fetchIngressJson<JsonRecord>(`ingress_control/broker/${id}/approve`, { method: "POST" });
  }

  async function dropBrokerIngress(id: string) {
    return fetchIngressJson<JsonRecord>(`ingress_control/broker/${id}/drop`, { method: "POST" });
  }

  const FOREIGN_LANGUAGE_SCOPE = "foreign_languages";

  async function fetchSystemProfile() {
    return command<SystemProfileResponse>("system_profile");
  }

  async function fetchLicenseStatus() {
    return command<LicenseStatus>("license_status");
  }

  async function fetchLicenseInstallation() {
    return command<{ installation_id: string }>("license_installation");
  }

  async function installLicense(token: string) {
    return command<LicenseStatus>("install_license", { token });
  }

  async function transitionOperatingProfile(request: {
    target: OperatingProfile;
    admin_username?: string;
    admin_password?: string;
  }) {
    return command<SystemProfileResponse | ProfileTransition>("transition_operating_profile", {
      request,
    });
  }

  async function preflightOperatingProfile(target: OperatingProfile) {
    return command<ProfileTransitionPreflight>("preflight_operating_profile", { target });
  }

  async function cancelProfileTransition() {
    return command<ProfileTransition>("cancel_profile_transition");
  }

  async function fetchAuthConfig() {
    return command<AuthConfigResponse>("auth_config");
  }

  async function fetchAuthMe() {
    return command<JsonRecord>("auth_me");
  }

  async function updateCurrentUser(request: UpdateCurrentUserInput) {
    return command<User>("update_current_user", { request });
  }

  async function changeCurrentPassword(request: ChangePasswordInput) {
    return command<TaskResponse>("change_current_password", { request });
  }

  async function listCurrentSessions() {
    return command<AuthSessionSummary[]>("list_current_sessions");
  }

  async function revokeCurrentSession(sessionId: string) {
    return command<TaskResponse>("revoke_current_session", { sessionId });
  }

  async function revokeOtherSessions() {
    return command<TaskResponse>("revoke_other_sessions");
  }

  async function listPersonalApiKeys() {
    return command<ApiKey[]>("list_personal_api_keys");
  }

  async function listPersonalApiKeyScopes() {
    return command<PersonalApiKeyScope[]>("list_personal_api_key_scopes");
  }

  async function createPersonalApiKey(request: CreatePersonalApiKeyInput) {
    return command<PersonalApiKeySecret>("create_personal_api_key", { request });
  }

  async function login(username: string, password: string) {
    return command<LoginResult>("login", { username, password });
  }

  async function refreshSession(refreshToken: string) {
    return command<LoginResult>("refresh_session", { refreshToken });
  }

  async function logout(refreshToken: string) {
    return command<TaskResponse>("logout", { refreshToken });
  }

  async function fetchAuthSettings() {
    return command<AuthSettings>("fetch_auth_settings");
  }

  async function saveAuthSettings(maxRefreshes: number) {
    return command<AuthSettings>("save_auth_settings", { maxRefreshes });
  }

  async function fetchServerSettings() {
    return command<ServerSettingsResponse>("fetch_server_settings");
  }

  async function saveServerSettings(settings: ServerSettingsValues) {
    return command<ServerSettingsResponse>("save_server_settings", { settings });
  }

  // push the access token to both runtimes: the web fetch layer and (on desktop) the tauri client.
  async function setAccessToken(token: string | null) {
    setHttpAuthToken(token);

    if (isTauriRuntime()) {
      await command<TaskResponse>("set_access_token", { token });
    }
  }

  async function listResourceGrants(resourceType: string, resourceId: string) {
    return command<JsonRecord[]>("list_resource_grants", { resourceType, resourceId });
  }

  async function createResourceGrant(
    resourceType: string,
    resourceId: string,
    principalType: "user" | "team",
    principalId: string,
    permission: "view" | "run" | "edit" | "own",
  ) {
    return command<JsonRecord>("create_resource_grant", {
      resourceType,
      resourceId,
      principalType,
      principalId,
      permission,
    });
  }

  async function revokeResourceGrant(resourceType: string, resourceId: string, grantId: string) {
    return command<TaskResponse>("revoke_resource_grant", { resourceType, resourceId, grantId });
  }

  async function transferResourceOwner(
    resourceType:
      | "workflow"
      | "pipeline"
      | "code_package"
      | "console_session"
      | "setting"
      | "execution_profile"
      | "orchestration_adapter"
      | "library_file"
      | "notification_policy"
      | "workspace",
    resourceId: string,
    scopeKind: "platform" | "organization" | "team" | "user",
    scopeId: string | null,
  ) {
    return command<JsonRecord>("transfer_resource_owner", {
      resourceType,
      resourceId,
      scopeKind,
      scopeId,
    });
  }

  async function fetchResourceOwner(resourceType: string, resourceId: string) {
    return command<JsonRecord>("fetch_resource_owner", { resourceType, resourceId });
  }

  async function listUsers() {
    return command<User[]>("list_users");
  }

  async function createUser(request: CreateUserInput) {
    return command<User>("create_user", { request });
  }

  async function updateUser(userId: string, request: UpdateUserInput) {
    return command<User>("update_user", { userId, request });
  }

  async function deleteUser(userId: string) {
    return command<TaskResponse>("delete_user", { userId });
  }

  async function listTeams() {
    return command<Team[]>("list_teams");
  }

  async function createTeam(name: string) {
    return command<Team>("create_team", { name });
  }

  async function updateTeam(teamId: string, name: string) {
    return command<Team>("update_team", { teamId, name });
  }

  async function deleteTeam(teamId: string) {
    return command<TaskResponse>("delete_team", { teamId });
  }

  async function listTeamMembers(teamId: string) {
    return command<User[]>("list_team_members", { teamId });
  }

  async function listUserTeams(userId: string) {
    return command<Team[]>("list_user_teams", { userId });
  }

  async function addTeamMember(
    teamId: string,
    userId: string,
    role: "owner" | "admin" | "operator" | "member",
  ) {
    return command<TaskResponse>("add_team_member", { teamId, userId, role });
  }

  async function removeTeamMember(teamId: string, userId: string) {
    return command<TaskResponse>("remove_team_member", { teamId, userId });
  }

  async function listApiKeys() {
    return command<ApiKey[]>("list_api_keys");
  }

  async function createApiKey(request: CreateApiKeyInput) {
    return command<CreateApiKeyResponse>("create_api_key", { request });
  }

  async function updateApiKey(keyId: string, request: UpdateApiKeyInput) {
    return command<ApiKey>("update_api_key", { keyId, request });
  }

  async function revokeApiKey(keyId: string) {
    return command<TaskResponse>("revoke_api_key", { keyId });
  }

  async function listDeadLetters(channel?: string, limit?: number) {
    return command<JsonRecord[]>("list_dead_letters", { channel, limit });
  }

  async function listBrokerMessages(filter: BrokerMessageFilter = {}) {
    if (filter.adapterId) {
      const query = new URLSearchParams({
        adapter_id: filter.adapterId,
        limit: String(filter.limit ?? 250),
      });
      return fetchIngressJson<JsonRecord[]>(`broker_messages?${query}`);
    }

    return command<JsonRecord[]>("list_broker_messages", filter);
  }

  async function listAuditLog(actorId?: string, action?: string, limit?: number) {
    return command<JsonRecord[]>("list_audit_log", { actorId, action, limit });
  }

  async function rotateApiKey(keyId: string) {
    return command<CreateApiKeyResponse>("rotate_api_key", { keyId });
  }

  async function grantResourceAccess(
    resourceType: string,
    workflowId: string,
    principalType: PrincipalType,
    principalId: string,
    permission: PermissionLevel,
  ) {
    return command<Grant>("create_resource_grant", {
      resourceType,
      resourceId: workflowId,
      principalType,
      principalId,
      permission,
    });
  }

  async function getServiceStatus() {
    return command<ServiceStatus>("get_service_status");
  }

  async function startServiceDiscovery() {
    return command("start_service_discovery");
  }

  async function fetchWorkflowRunEffectArtifacts(workflowRunId: string) {
    const effects = await fetchWorkflowEffects(workflowRunId);
    const output = await Promise.all(effects.map((effect) => fetchWorkflowEffectOutput(effect.id)));

    return workflowEffectArtifacts(output.flat());
  }

  async function fetchWorkflowContinuations(workflowRunId: string) {
    return command<WorkflowContinuation[]>("fetch_workflow_continuations", { workflowRunId });
  }

  async function fetchWorkflowEffects(workflowRunId: string) {
    return command<WorkflowEffect[]>("fetch_workflow_effects", { workflowRunId });
  }

  async function fetchWorkflowEffectOutput(effectId: string) {
    return command<WorkflowEffectOutputEvent[]>("fetch_workflow_effect_output", { effectId });
  }

  async function settleWorkflowEffect(
    effectId: string,
    status: "succeeded" | "failed" | "rejected" | "timed_out" | "canceled",
    output: JsonValue | null = null,
    message: string | null = null,
  ) {
    return command<TaskResponse>("settle_workflow_effect", { effectId, status, output, message });
  }

  async function fetchWorkflowJournal(workflowRunId: string) {
    return command<WorkflowJournalRecord[]>("fetch_workflow_journal", { workflowRunId });
  }

  async function fetchWorkflowVmCursors(workflowRunId: string) {
    return command<WorkflowVmCursor[]>("fetch_workflow_cursors", { workflowRunId });
  }

  // The edges a single run actually walked, in order, reconstructed from the immutable VM journal.
  async function fetchWorkflowRunTransitions(workflowRunId: string) {
    return command<NodeTransition[]>("fetch_workflow_run_transitions", { workflowRunId });
  }

  // aggregated `from -> to` edges out of one node across every run of its workflow.
  async function fetchWorkflowNodeTransitions(workflowId: string, nodeId: string) {
    return command<NodeTransitionStat[]>("fetch_workflow_node_transitions", { workflowId, nodeId });
  }

  async function fetchWorkflows() {
    return command<WorkflowDefinition[]>("fetch_workflows");
  }

  async function saveWorkflow(workflow: WorkflowDefinition, contractOverrideReason?: string) {
    return command<WorkflowDefinition>("save_workflow", {
      workflow,
      ...(contractOverrideReason ? { contractOverrideReason } : {}),
    });
  }

  async function saveWorkflowBundle(request: WorkflowBundle) {
    return command<WorkflowBundle>("save_workflow_bundle", { request });
  }

  async function simulateWorkflow(request: WorkflowSimulateRequest) {
    return command<SimulationRun>("simulate_workflow", { request });
  }

  async function saveWorkflowRexRap(request: WorkflowRexRapSaveRequest) {
    return command<WorkflowBundle>("save_workflow_rexrap", { request });
  }

  async function compileRexRap(source: string, enabled: boolean) {
    return command<WorkflowDefinition>("compile_rexrap", { source, enabled });
  }

  async function analyzeRexRap(
    source: string,
    sourcePath?: string | null,
    document: RexRapDocumentKind = "workflow",
  ) {
    return command<RexRapDiagnostic[]>("analyze_rexrap", {
      source,
      sourcePath: sourcePath ?? null,
      document,
    });
  }

  async function completeRexRap(request: RexRapCompletionRequest) {
    return command<RexRapCompletionResponse>("complete_rexrap", { request });
  }

  async function hoverRexRap(request: RexRapHoverRequest) {
    return command<RexRapHoverResponse | null>("hover_rexrap", { request });
  }

  async function formatRexRap(source: string, document: RexRapDocumentKind = "workflow") {
    return command<string>("format_rexrap", { source, document });
  }

  async function decompileToRexRap(workflow: WorkflowDefinition) {
    return command<string>("decompile_to_rexrap", { workflow });
  }

  async function renderRexRapProgram(program: unknown) {
    return command<string>("render_rexrap_program", { program });
  }

  async function evaluateExpression(source: string, context: unknown) {
    return command<unknown>("evaluate_expression", { source, context });
  }

  function requireTauriDevPack() {
    if (!isTauriRuntime()) {
      throw new Error("Dev pack file access is only available in the Tauri desktop app.");
    }
  }

  async function inspectDevPack(path: string, skipSettings = false) {
    requireTauriDevPack();
    return command<DevPackInspectResult>("inspect_dev_pack", { path, skipSettings });
  }

  async function readDevPackFile(path: string) {
    requireTauriDevPack();
    return command<DevPackTextFile>("read_dev_pack_file", { path });
  }

  async function writeDevPackFile(path: string, content: string) {
    requireTauriDevPack();
    return command<DevPackTextFile>("write_dev_pack_file", { path, content });
  }

  async function applyDevPack(path: string, skipSettings = false) {
    requireTauriDevPack();
    return command<DevPackApplyResult>("apply_dev_pack", { path, skipSettings });
  }

  async function deleteWorkflow(workflowId: string) {
    return command<TaskResponse>("delete_workflow", { workflowId });
  }

  async function duplicateWorkflow(
    workflowId: string,
    bump: "major" | "minor" | "patch" = "minor",
  ) {
    return command<WorkflowDefinition>("duplicate_workflow", { workflowId, bump });
  }

  async function fetchWorkflowRevisions(workflowId: string, limit?: number) {
    return command<WorkflowRevision[]>("fetch_workflow_revisions", { workflowId, limit });
  }

  async function fetchWorkflowRevision(workflowId: string, revision: number) {
    return command<WorkflowRevision>("fetch_workflow_revision", { workflowId, revision });
  }

  async function restoreWorkflowRevision(
    workflowId: string,
    revision: number,
    contractOverrideReason?: string,
  ) {
    return command<WorkflowDefinition>("restore_workflow_revision", {
      workflowId,
      revision,
      ...(contractOverrideReason ? { contractOverrideReason } : {}),
    });
  }

  async function fetchWorkflowTriggers(workflowId: string) {
    return command<WorkflowTrigger[]>("fetch_workflow_triggers", { workflowId });
  }

  async function saveWorkflowTrigger(trigger: WorkflowTrigger, creating: boolean) {
    return command<WorkflowTrigger>("save_workflow_trigger", { trigger, creating });
  }

  async function deleteWorkflowTrigger(triggerId: string) {
    return command<TaskResponse>("delete_workflow_trigger", { triggerId });
  }

  // triggers whose next execution has come due. the scheduler reads this too; the console exposes it
  // so an operator can see what is about to fire.
  async function fetchDueTriggers() {
    return command<WorkflowTrigger[]>("fetch_due_triggers", {});
  }

  // fire a trigger by hand, which creates a run exactly as the schedule would have.
  async function createTriggerRun(triggerId: string, parameters: unknown = {}, debug = false) {
    return command<JsonRecord>("create_trigger_run", { triggerId, parameters, debug });
  }

  // one workflow's bundle, or the whole set when no id is given.
  async function exportWorkflowBundle(workflowId?: string) {
    return command<WorkflowBundle>("export_workflow_bundle", { workflowId: workflowId ?? null });
  }

  async function fetchPipelines() {
    return command<Pipeline[]>("fetch_pipelines");
  }

  async function fetchPipeline(pipelineId: string) {
    return command<Pipeline>("fetch_pipeline", { pipelineId });
  }

  async function savePipeline(pipeline: Pipeline) {
    return command<Pipeline>("save_pipeline", { pipeline });
  }

  async function fetchPipelineRexRap(pipelineId: string) {
    return command<string>("fetch_pipeline_rexrap", { pipelineId });
  }

  async function savePipelineRexRap(pipelineId: string, source: string) {
    return command<Pipeline>("save_pipeline_rexrap", { pipelineId, source });
  }

  async function deletePipeline(pipelineId: string) {
    return command<TaskResponse>("delete_pipeline", { pipelineId });
  }

  // reassign a pipeline's owning organization; null makes it platform-global.
  async function setPipelineOwner(pipelineId: string, orgId: string | null) {
    await transferResourceOwner(
      "pipeline",
      pipelineId,
      orgId == null ? "platform" : "organization",
      orgId,
    );
    return fetchPipeline(pipelineId);
  }

  async function fetchPipelineTriggers(pipelineId: string) {
    return command<PipelineTrigger[]>("fetch_pipeline_triggers", { pipelineId });
  }

  async function savePipelineTrigger(trigger: PipelineTrigger, creating: boolean) {
    return command<PipelineTrigger>("save_pipeline_trigger", { trigger, creating });
  }

  async function deletePipelineTrigger(triggerId: string) {
    return command<TaskResponse>("delete_pipeline_trigger", { triggerId });
  }

  async function createPipelineRun(pipelineId: string, parameters: unknown = {}) {
    return command<PipelineRun>("create_pipeline_run", { pipelineId, parameters });
  }

  async function admitPipelineIngress(pipelineId: string, input: PipelineIngressInput) {
    return command<import("../domain/models").IngressResponse>("admit_pipeline_ingress", {
      pipelineId,
      request: input,
    });
  }

  async function fetchPipelineRuns() {
    return command<PipelineRun[]>("fetch_pipeline_runs");
  }

  async function fetchOrchestrations(filters: Record<string, unknown> = {}) {
    return command<import("../domain/models").OrchestrationBinding[]>("fetch_orchestrations", {
      filters,
    });
  }

  async function fetchOrchestration(orchestrationId: string) {
    return command<import("../domain/models").OrchestrationBinding>("fetch_orchestration", {
      orchestrationId,
    });
  }

  async function fetchOrchestrationEpochs(orchestrationId: string) {
    return command<import("../domain/models").OrchestrationEpoch[]>("fetch_orchestration_epochs", {
      orchestrationId,
    });
  }

  async function fetchOrchestrationEvents(orchestrationId: string) {
    return command<import("../domain/models").OrchestrationReduction[]>(
      "fetch_orchestration_events",
      {
        orchestrationId,
      },
    );
  }

  async function fetchOrchestrationEvidence(orchestrationId: string) {
    return command<import("../domain/models").OrchestrationEvidence[]>(
      "fetch_orchestration_evidence",
      {
        orchestrationId,
      },
    );
  }

  async function fetchOrchestrationCommands(orchestrationId: string) {
    return command<import("../domain/models").OrchestrationCommand[]>(
      "fetch_orchestration_commands",
      {
        orchestrationId,
      },
    );
  }

  async function fetchOrchestrationWorkspaces(orchestrationId: string) {
    return command<import("../domain/models").WorkspaceLease[]>("fetch_orchestration_workspaces", {
      orchestrationId,
    });
  }

  async function fetchOrchestrationAliases(orchestrationId: string) {
    return command<import("../domain/models").OrchestrationCorrelationAlias[]>(
      "fetch_orchestration_aliases",
      { orchestrationId },
    );
  }

  async function addOrchestrationAlias(
    orchestrationId: string,
    source: string,
    scope: string,
    correlationKey: string,
  ) {
    return command<import("../domain/models").OrchestrationCorrelationAlias>(
      "add_orchestration_alias",
      { orchestrationId, source, scope, correlationKey },
    );
  }

  async function deleteOrchestrationAlias(orchestrationId: string, aliasId: string) {
    return command<TaskResponse>("delete_orchestration_alias", { orchestrationId, aliasId });
  }

  async function fetchExternalOperations(orchestrationId: string) {
    return command<import("../domain/models").ExternalOperation[]>("fetch_external_operations", {
      orchestrationId,
    });
  }

  async function resolveExternalOperation(
    orchestrationId: string,
    operationId: string,
    resolution: "succeeded" | "failed" | "retry",
    reason: string,
    receipt: unknown = null,
  ) {
    return command<import("../domain/models").ExternalOperation>("resolve_external_operation", {
      orchestrationId,
      operationId,
      resolution,
      reason,
      receipt,
    });
  }

  async function fetchAdapterKinds() {
    return command<import("../domain/models").AdapterKindCatalogEntry[]>("fetch_adapter_kinds");
  }

  async function fetchAdapters() {
    return command<import("../domain/models").AdapterDefinition[]>("fetch_adapters");
  }

  async function fetchAdapterSummaries() {
    return command<import("../domain/models").AdapterRuntimeSummary[]>("fetch_adapter_summaries");
  }

  async function fetchAdapter(adapterId: string) {
    return command<import("../domain/models").AdapterDefinition>("fetch_adapter", { adapterId });
  }

  async function fetchAdapterRevisions(adapterId: string) {
    return command<import("../domain/models").AdapterRevision[]>("fetch_adapter_revisions", {
      adapterId,
    });
  }

  async function fetchAdapterPollStatus(adapterId: string) {
    return command<import("../domain/models").AdapterPollStatus>("fetch_adapter_poll_status", {
      adapterId,
    });
  }

  async function applyAdapter(adapter: AdapterApplyInput, adapterId?: string) {
    return command<import("../domain/models").AdapterDefinition>("apply_adapter", {
      adapter,
      adapterId,
    });
  }

  async function validateAdapterDraft(adapter: AdapterApplyInput) {
    return command<{ issues: AdapterValidationIssue[] }>("validate_adapter_draft", { adapter });
  }

  async function testAdapterDraft(
    draft: AdapterApplyInput,
    headers: Record<string, string>,
    bodyBase64: string,
  ) {
    return command<unknown>("test_adapter_draft", { draft, headers, bodyBase64 });
  }

  async function setAdapterEnabled(adapterId: string, enabled: boolean) {
    return command<import("../domain/models").AdapterDefinition>("set_adapter_enabled", {
      adapterId,
      enabled,
    });
  }

  async function deleteAdapter(adapterId: string) {
    return command("delete_adapter", { adapterId });
  }

  async function testAdapter(
    adapterId: string,
    headers: Record<string, string>,
    bodyBase64: string,
  ) {
    return command<unknown>("test_adapter", { adapterId, headers, bodyBase64 });
  }

  async function fetchAdapterHealth() {
    return command<unknown>("fetch_adapter_health");
  }

  async function reloadAdapterHost() {
    return command<unknown>("reload_adapter_host");
  }

  async function sendOrchestrationIntent(
    orchestrationId: string,
    intent: string,
    reason: string,
    payload: unknown = {},
    idempotencyKey: string = crypto.randomUUID(),
  ) {
    return command("send_orchestration_intent", {
      orchestrationId,
      intent,
      reason,
      payload,
      idempotencyKey,
    });
  }

  async function requeueOrchestration(
    orchestrationId: string,
    reason: string,
    idempotencyKey: string = crypto.randomUUID(),
  ) {
    return command<import("../domain/models").OrchestrationBinding>("requeue_orchestration", {
      orchestrationId,
      reason,
      idempotencyKey,
    });
  }

  async function fetchPipelineRun(pipelineRunId: string) {
    return command<PipelineRunDetail>("fetch_pipeline_run", { pipelineRunId });
  }

  async function deletePipelineRun(pipelineRunId: string) {
    return command<TaskResponse>("delete_pipeline_run", { pipelineRunId });
  }

  async function cancelPipelineRun(pipelineRunId: string, override?: ManagedRunOverrideOptions) {
    return command<TaskResponse>("cancel_pipeline_run", {
      pipelineRunId,
      overrideReason: override?.reason ?? null,
      idempotencyKey: override?.idempotencyKey ?? null,
    });
  }

  async function pausePipelineRun(pipelineRunId: string, override?: ManagedRunOverrideOptions) {
    return command<TaskResponse>("pause_pipeline_run", {
      pipelineRunId,
      overrideReason: override?.reason ?? null,
      idempotencyKey: override?.idempotencyKey ?? null,
    });
  }

  async function resumePipelineRun(pipelineRunId: string, override?: ManagedRunOverrideOptions) {
    return command<TaskResponse>("resume_pipeline_run", {
      pipelineRunId,
      overrideReason: override?.reason ?? null,
      idempotencyKey: override?.idempotencyKey ?? null,
    });
  }

  async function retryPipelineMember(
    pipelineRunId: string,
    memberKey: string,
    parameters: unknown = {},
    override?: ManagedRunOverrideOptions,
  ) {
    return command<PipelineMemberAttempt>("retry_pipeline_member", {
      pipelineRunId,
      memberKey,
      parameters,
      overrideReason: override?.reason ?? null,
      idempotencyKey: override?.idempotencyKey ?? null,
    });
  }

  // resolve a pipeline run's pending inquiry (a member with the `inquire` failure mode paused it).
  // `continue` fires the failed member's onward pipeline links and resumes; `abort` settles the run
  // `failed` now.
  async function resolvePipelineRun(
    pipelineRunId: string,
    decision: "continue" | "abort",
    resolvedBy?: string | null,
    message?: string | null,
  ) {
    return command<PipelineRun>("resolve_pipeline_run", {
      pipelineRunId,
      decision,
      resolvedBy: resolvedBy ?? null,
      message: message ?? null,
    });
  }

  async function createWorkflowRun(
    workflowId: string,
    options: { debug?: boolean; parameters?: unknown; fileIds?: string[] } = {},
  ) {
    return command<WorkflowRunCreated>("create_workflow_run", {
      workflowId,
      debug: Boolean(options.debug),
      parameters: options.parameters ?? {},
      fileIds: options.fileIds ?? [],
    });
  }

  async function fetchWorkflowRuns(workflowId?: string) {
    return command<RunSummary[]>("fetch_workflow_runs", { workflowId });
  }

  async function fetchWorkflowRun(workflowRunId: string): Promise<WorkflowRunDetail> {
    const detail = await command<Omit<WorkflowRunDetail, "timeline">>("fetch_workflow_run", {
      workflowRunId,
    });
    return { ...detail, timeline: vmTimelineEntries(detail) };
  }

  async function deleteWorkflowRun(workflowRunId: string) {
    return command<TaskResponse>("delete_workflow_run", { workflowRunId });
  }

  async function stepWorkflowRun(workflowRunId: string, cursor?: string | null) {
    return command<TaskResponse>("step_workflow_run", { workflowRunId, cursor });
  }

  async function continueWorkflowRun(workflowRunId: string, cursor?: string | null) {
    return command<TaskResponse>("continue_workflow_run", { workflowRunId, cursor });
  }

  async function setWorkflowRunBreakpoints(workflowRunId: string, breakpoints: string[]) {
    return command<TaskResponse>("set_workflow_run_breakpoints", {
      workflowRunId,
      breakpoints,
    });
  }

  async function runWorkflowToNode(workflowRunId: string, cursor: string, nodeId: string) {
    return command<TaskResponse>("run_workflow_to_node", { workflowRunId, cursor, nodeId });
  }

  async function setWorkflowRunPauseOnFailure(workflowRunId: string, enabled: boolean) {
    return command<TaskResponse>("set_workflow_run_pause_on_failure", {
      workflowRunId,
      enabled,
    });
  }

  async function cancelWorkflowRun(workflowRunId: string, override?: ManagedRunOverrideOptions) {
    return command<TaskResponse>("cancel_workflow_run", {
      workflowRunId,
      overrideReason: override?.reason ?? null,
      idempotencyKey: override?.idempotencyKey ?? null,
    });
  }

  async function controlWorkflowEffectTerminal(effectId: string, control: WorkflowTerminalControl) {
    return command<TaskResponse>("control_workflow_effect_terminal", { effectId, control });
  }

  async function steerMission(orchestrationId: string, message: string) {
    return command<TaskResponse>("steer_mission", { orchestrationId, message });
  }

  async function pauseWorkflowRun(workflowRunId: string, override?: ManagedRunOverrideOptions) {
    return command<TaskResponse>("pause_workflow_run", {
      workflowRunId,
      overrideReason: override?.reason ?? null,
      idempotencyKey: override?.idempotencyKey ?? null,
    });
  }

  async function resumeWorkflowRun(workflowRunId: string, override?: ManagedRunOverrideOptions) {
    return command<TaskResponse>("resume_workflow_run", {
      workflowRunId,
      overrideReason: override?.reason ?? null,
      idempotencyKey: override?.idempotencyKey ?? null,
    });
  }

  async function replayWorkflowRun(
    workflowRunId: string,
    options: { fromStepId?: string; override?: ManagedRunOverrideOptions } = {},
  ) {
    const plan = await fetchReplayPlan(workflowRunId, options.fromStepId);

    if (!(await reviewReplayPlan(plan)) || plan.verdict === "blocked") {
      throw new Error("Replay canceled; no run was created.");
    }

    return command<WorkflowRunCreated>("replay_workflow_run", {
      workflowRunId,
      fromStepId: options.fromStepId ?? null,
      planFingerprint: plan.plan_fingerprint,
      acknowledgeReview: plan.verdict === "review",
      overrideReason: options.override?.reason ?? null,
      idempotencyKey: options.override?.idempotencyKey ?? null,
    });
  }

  function fetchReplayPlan(workflowRunId: string, fromStepId?: string) {
    return command<ReplayPlan>("fetch_replay_plan", {
      workflowRunId,
      fromStepId: fromStepId ?? null,
    });
  }

  function fetchWorkflowContractImpact(workflow: WorkflowDefinition) {
    return command<WorkflowContractImpact>("workflow_contract_impact", { workflow });
  }

  async function renameWorkflowRun(workflowRunId: string, name: string | null) {
    return command<TaskResponse>("rename_workflow_run", { workflowRunId, name });
  }

  async function fetchNotifications(options: NotificationListOptions = {}) {
    return command<Notification[]>("fetch_notifications", {
      unreadOnly: Boolean(options.unreadOnly),
      limit: options.limit ?? 200,
    });
  }

  async function markNotificationRead(notificationId: string) {
    return command<Notification>("mark_notification_read", { notificationId });
  }

  async function markAllNotificationsRead() {
    return command<TaskResponse>("mark_all_notifications_read");
  }

  async function deleteNotification(notificationId: string) {
    return command<TaskResponse>("delete_notification", { notificationId });
  }

  async function applyNotificationAction(
    notificationId: string,
    actionId: string,
    input: JsonValue | null,
  ) {
    return command<JsonValue>("apply_notification_action", { notificationId, actionId, input });
  }

  async function fetchNotificationDeliveries(notificationId: string) {
    return command<NotificationDelivery[]>("fetch_notification_deliveries", { notificationId });
  }

  async function fetchNotificationPolicies(workflowId?: string) {
    return command<NotificationPolicy[]>("fetch_notification_policies", { workflowId });
  }

  async function createNotificationPolicy(policy: NewNotificationPolicy) {
    return command<NotificationPolicy>("create_notification_policy", { policy });
  }

  async function updateNotificationPolicy(policyId: string, policy: NewNotificationPolicy) {
    return command<NotificationPolicy>("update_notification_policy", { policyId, policy });
  }

  async function deleteNotificationPolicy(policyId: string) {
    return command<TaskResponse>("delete_notification_policy", { policyId });
  }

  async function fetchFreezeWindows(activeOnly = false) {
    return command<FreezeWindow[]>("fetch_freeze_windows", { activeOnly });
  }

  async function createFreezeWindow(window: NewFreezeWindow) {
    return command<FreezeWindow>("create_freeze_window", { window });
  }

  async function updateFreezeWindow(windowId: string, window: NewFreezeWindow) {
    return command<FreezeWindow>("update_freeze_window", { windowId, window });
  }

  async function deleteFreezeWindow(windowId: string) {
    return command<TaskResponse>("delete_freeze_window", { windowId });
  }

  async function backfillWorkflowTrigger(triggerId: string, request: BackfillRequest) {
    return command<BackfillResponse>("backfill_workflow_trigger", { triggerId, request });
  }

  async function createCalendarSubscription(scope: CalendarScope, orgId?: string | null) {
    return command<CalendarSubscriptionSecret>("create_calendar_subscription", { scope, orgId });
  }

  async function deleteCalendarSubscription(subscriptionId: string): Promise<void> {
    await command<unknown>("delete_calendar_subscription", { subscriptionId });
  }

  function calendarSubscriptionUrl(token: string, serviceUrl?: string | null): string {
    const base = (serviceUrl?.trim() ? serviceUrl : apiBaseUrl()).replace(/\/+$/, "");
    const path = `${base}/calendar/${encodeURIComponent(token)}/runinator.ics`;
    return typeof window === "undefined" ? path : new URL(path, window.location.origin).toString();
  }

  function downloadScheduleCalendar(scope: CalendarScope, orgId?: string | null) {
    if (isTauriRuntime()) {
      return command<number[]>("download_schedule_calendar", { scope, orgId }).then(
        (bytes) => new Blob([new Uint8Array(bytes)], { type: "text/calendar;charset=utf-8" }),
      );
    }

    const query = new URLSearchParams({ scope });

    if (orgId) {
      query.set("org_id", orgId);
    }

    return downloadBinary(`schedules/calendar.ics?${query.toString()}`);
  }

  async function deleteArtifact(artifactId: string) {
    return command<TaskResponse>("delete_artifact", { artifactId });
  }

  async function deleteGate(gateId: string) {
    return command<TaskResponse>("delete_gate", { gateId });
  }

  async function deleteAutomationEvent(eventId: string) {
    return command<TaskResponse>("delete_automation_event", { eventId });
  }

  async function fetchReplicaSamples(replicaId: string, sinceSeconds?: number) {
    return command<ReplicaSampleSeries>("fetch_replica_samples", { replicaId, sinceSeconds });
  }

  async function fetchReplicaProviders(replicaId: string) {
    return command<ReplicaProviderRegistration[]>("fetch_replica_providers", { replicaId });
  }

  async function setWorkflowOwner(workflowId: string, orgId: string | null) {
    await transferResourceOwner(
      "workflow",
      workflowId,
      orgId == null ? "platform" : "organization",
      orgId,
    );

    const workflow = (await fetchWorkflows()).find((candidate) => candidate.id === workflowId);

    if (workflow == null) {
      throw new Error(`Workflow ${workflowId} was not returned after its ownership transfer`);
    }

    return workflow;
  }

  async function fetchSupervisorStatus() {
    return command<SupervisorStatus>("fetch_supervisor_status");
  }

  async function fetchResourceRecords(endpoint: string) {
    return command<JsonRecord[]>("fetch_resource_records", { endpoint });
  }

  async function fetchProviders() {
    return command<ProviderMetadata[]>("fetch_providers");
  }

  async function fetchRexRapPackageVersions() {
    return command<ProviderMetadata[]>("fetch_rexrap_package_versions");
  }

  async function fetchNodeKinds() {
    return command<WorkflowNodeKindMetadata[]>("fetch_node_kinds");
  }

  async function fetchTriggerKinds() {
    return command<WorkflowTriggerKindMetadata[]>("fetch_trigger_kinds");
  }

  async function fetchEnumCatalogs() {
    return command<EnumCatalogMetadata[]>("fetch_enum_catalogs");
  }

  async function fetchReplicas() {
    return command<ReplicaListResponse>("fetch_replicas");
  }

  async function createAgentDirective(replicaId: string, kind: AgentDirectiveKind) {
    return command<AgentDirectiveRecord>("create_agent_directive", { replicaId, kind });
  }

  async function listAgentDirectives(replicaId: string, limit = 50) {
    return command<AgentDirectiveRecord[]>("list_agent_directives", { replicaId, limit });
  }

  async function createAgentEnrollmentToken(request: CreateAgentEnrollmentTokenInput) {
    return command<CreateAgentEnrollmentTokenResponse>("create_agent_enrollment_token", {
      request,
    });
  }

  async function listAgentEnrollmentTokens() {
    return command<AgentEnrollmentToken[]>("list_agent_enrollment_tokens");
  }

  async function revokeAgentEnrollmentToken(tokenId: string) {
    return command<TaskResponse>("revoke_agent_enrollment_token", { tokenId });
  }

  async function listAgentMachines() {
    return command<AgentMachineEnrollment[]>("list_agent_machines");
  }

  async function invalidateAgentMachine(machineId: string) {
    return command<TaskResponse>("invalidate_agent_machine", { machineId });
  }

  async function kickReplica(replicaId: string) {
    return command<ReplicaRecord>("kick_replica", { replicaId });
  }

  async function fetchNodeBackends() {
    return command<NodeBackendsResponse>("fetch_node_backends");
  }

  async function fetchNodes() {
    return command<ProvisionedGroup[]>("fetch_nodes");
  }

  async function scaleNodes(request: ScaleNodesRequest) {
    return command<ProvisionedGroup>("scale_nodes", { request });
  }

  async function stopNode(request: StopNodeRequest) {
    return command<JsonRecord>("stop_node", { request });
  }

  async function listMyOrgs() {
    return command<OrgMembershipView[]>("list_my_orgs");
  }

  async function listOrgs() {
    return command<Organization[]>("list_orgs");
  }

  async function createOrg(name: string) {
    return command<Organization>("create_org", { name });
  }

  async function updateOrg(orgId: string, name: string) {
    return command<Organization>("update_org", { orgId, name });
  }

  async function deleteOrg(orgId: string) {
    return command<JsonRecord>("delete_org", { orgId });
  }

  async function switchOrg(orgId: string) {
    return command<OrgContextResponse>("switch_org", { orgId });
  }

  async function switchPlatform() {
    return command<PlatformContextResponse>("switch_platform");
  }

  async function listOrgMembers(orgId: string) {
    return command<OrgMembership[]>("list_org_members", { orgId });
  }

  async function addOrgMember(orgId: string, userId: string, role: OrgRole) {
    return command<JsonRecord>("add_org_member", { orgId, userId, role });
  }

  async function updateOrgMember(orgId: string, userId: string, role: OrgRole) {
    return command<JsonRecord>("update_org_member", { orgId, userId, role });
  }

  async function removeOrgMember(orgId: string, userId: string) {
    return command<JsonRecord>("remove_org_member", { orgId, userId });
  }

  async function fetchRateCard() {
    return command<RateCard>("fetch_rate_card");
  }

  async function updateAiRateCard(aiEntries: AiRateEntry[]) {
    return command<RateCard>("update_ai_rate_card", { aiEntries });
  }

  async function fetchRunAiUsage(workflowRunId: string) {
    return command<AiUsageReport>("fetch_run_ai_usage", { workflowRunId });
  }

  async function fetchWorkflowAiUsage(
    workflowId: string,
    since?: string | null,
    until?: string | null,
  ) {
    return command<AiUsageReport>("fetch_workflow_ai_usage", { workflowId, since, until });
  }

  async function fetchOrgNodes(orgId: string) {
    return command<OrgNodesResponse>("fetch_org_nodes", { orgId });
  }

  async function scaleOrgNodes(orgId: string, request: ScaleOrgNodesRequest) {
    return command<OrgResourceGroup>("scale_org_nodes", { orgId, request });
  }

  async function fetchOrgQuota(orgId: string) {
    return command<OrgQuota>("fetch_org_quota", { orgId });
  }

  async function fetchOrgUsage(orgId: string) {
    return command<OrgUsage>("fetch_org_usage", { orgId });
  }

  async function fetchCredentials() {
    return command<CredentialSummary[]>("fetch_credentials");
  }

  async function fetchCredential(scope: string, name: string, kind: SettingKind = "secret") {
    return command<CredentialDetail>("fetch_credential", { scope, name, kind });
  }

  async function saveCredential(
    scope: string,
    name: string,
    value: unknown,
    kind: SettingKind = "secret",
    schema?: unknown,
    expiresAt?: string | null,
  ) {
    return command<TaskResponse>("save_credential", {
      request: { scope, name, value, kind, schema, expires_at: expiresAt },
    });
  }

  async function moveCredential(id: string, scope: string, name: string, kind: SettingKind) {
    return command<CredentialSummary>("move_credential", {
      settingId: id,
      request: { scope, name, kind },
    });
  }

  async function deleteCredential(scope: string, name: string, kind: SettingKind = "secret") {
    return command<TaskResponse>("delete_credential", { scope, name, kind });
  }

  async function fetchForeignLanguageRuntime(language: string) {
    return fetchCredential(FOREIGN_LANGUAGE_SCOPE, language, "config") as Promise<
      CredentialDetail & { value?: Partial<ForeignLanguageRuntimeConfig> }
    >;
  }

  async function saveForeignLanguageRuntime(language: string, value: ForeignLanguageRuntimeConfig) {
    return saveCredential(FOREIGN_LANGUAGE_SCOPE, language, value, "config");
  }

  // pending approval requests, all of them or one run's.
  async function fetchApprovals(workflowRunId?: string) {
    return command<JsonRecord[]>("fetch_approvals", { workflowRunId: workflowRunId ?? null });
  }

  async function approveApproval(approvalId: string, resolution: ApprovalResolution = {}) {
    return settleWorkflowEffect(
      approvalId,
      "succeeded",
      (resolution.output ?? { decision: "approved" }) as JsonValue,
      resolution.message ?? null,
    );
  }

  async function rejectApproval(approvalId: string, resolution: ApprovalResolution = {}) {
    // "rejected", not "failed": the graph routes an approval's on_reject edge apart from its
    // on_failure edge, and the terminal effect status is what the VM classifies the failure by.
    return settleWorkflowEffect(
      approvalId,
      "rejected",
      (resolution.output ?? { decision: "rejected" }) as JsonValue,
      resolution.message ?? null,
    );
  }

  async function fetchGates(workflowRunId?: string, status?: string) {
    const query = new URLSearchParams();

    if (workflowRunId?.trim()) {
      query.set("workflow_run_id", workflowRunId.trim());
    }

    if (status?.trim()) {
      query.set("status", status.trim());
    }

    const suffix = query.size ? `?${query.toString()}` : "";
    return command<GateRecord[]>("fetch_resource_records", { endpoint: `gates${suffix}` });
  }

  async function openGate(gateId: string, reason?: string) {
    return settleWorkflowEffect(
      gateId,
      "succeeded",
      { open: true, reason: reason ?? null },
      reason,
    );
  }

  async function closeGate(gateId: string, reason?: string) {
    return settleWorkflowEffect(
      gateId,
      "succeeded",
      { open: false, reason: reason ?? null },
      reason,
    );
  }

  async function deliverSignal(workflowRunId: string, name: string, payload: unknown = {}) {
    return command<TaskResponse>("deliver_signal", { workflowRunId, name, payload });
  }

  /**
   * ask a run to raise an interrupt.
   *
   * this only *records* the request on the continuation. the VM decides whether it can be serviced on the
   * next drive, and every refusal is silent, so a `success` response means "recorded", not "raised".
   */
  async function requestRunInterrupt(
    workflowRunId: string,
    source: string,
    payload: unknown,
    continuationId: string,
  ) {
    return command<TaskResponse>("request_run_interrupt", {
      workflowRunId,
      source,
      payload,
      continuationId,
    });
  }

  async function fetchStarterPacks() {
    return command<StarterPackSummary[]>("fetch_starter_packs", {});
  }

  async function installStarterPack(key: string) {
    return command<PackImportResult>("install_starter_pack", { key });
  }

  /** Upload a compiled pack ZIP. Source packs are compiled locally before reaching this endpoint. */
  async function importPackArchive(bytes: ArrayBuffer, overwrite = false) {
    return command<PackImportResult>(
      "import_pack_archive",
      isTauriRuntime() ? { base64: base64Encode(bytes), overwrite } : { bytes, overwrite },
    );
  }

  // ---- VM-native workflow files ----

  async function fetchWorkflowFiles() {
    return command<WorkflowFile[]>("list_workflow_files", {});
  }

  async function fetchExecutionProfiles() {
    return command<import("../domain/models").ExecutionProfile[]>("list_execution_profiles", {});
  }

  async function fetchExecutionProfileCollectionStatuses() {
    return command<import("../domain/models").ExecutionProfileCollectionStatus[]>(
      "list_execution_profile_collection_statuses",
      {},
    );
  }

  async function putExecutionProfile(
    profileId: string,
    profile: import("../domain/models").ExecutionProfileInput,
  ) {
    return command<import("../domain/models").ExecutionProfile>("put_execution_profile", {
      profileId,
      profile,
    });
  }

  async function deleteExecutionProfile(profileId: string) {
    return command<{ success: boolean }>("delete_execution_profile", { profileId });
  }

  async function rotateExecutionProfile(profileId: string) {
    return command<{ success: boolean }>("rotate_execution_profile", { profileId });
  }

  async function testExecutionProfile(profileId: string) {
    return command<{ success: boolean }>("test_execution_profile", { profileId });
  }

  async function uploadWorkflowFile(path: string, file: File, staged = false) {
    const bytes = await file.arrayBuffer();

    if (isTauriRuntime()) {
      return command<WorkflowFile>(staged ? "stage_workflow_file" : "upload_workflow_file", {
        path,
        mimeType: file.type || "application/octet-stream",
        base64: base64Encode(bytes),
      });
    }

    return command<WorkflowFile>(staged ? "stage_workflow_file" : "upload_workflow_file", {
      path,
      mimeType: file.type || "application/octet-stream",
      bytes,
    });
  }

  async function archiveWorkflowFile(fileId: string) {
    return command<{ success: boolean }>("archive_workflow_file", { fileId });
  }

  async function downloadBinary(path: string): Promise<Blob> {
    const token = httpAuthToken();
    const response = await fetch(`${apiBaseUrl()}/${path.replace(/^\/+/, "")}`, {
      headers: token ? { authorization: `Bearer ${token}` } : undefined,
    });

    if (!response.ok) {
      throw new Error(`Download failed (${String(response.status)})`);
    }

    return response.blob();
  }

  function downloadWorkflowFileContent(fileId: string) {
    if (isTauriRuntime()) {
      return command<number[]>("download_workflow_file", { fileId }).then(
        (bytes) => new Blob([new Uint8Array(bytes)]),
      );
    }

    return downloadBinary(`workflow_files/${encodeURIComponent(fileId)}/content`);
  }

  function downloadWorkflowEffectArtifact(effectId: string, eventId: string) {
    if (isTauriRuntime()) {
      return command<number[]>("download_workflow_effect_artifact", { effectId, eventId }).then(
        (bytes) => new Blob([new Uint8Array(bytes)]),
      );
    }

    return downloadBinary(
      `workflow_effects/${encodeURIComponent(effectId)}/output/${encodeURIComponent(eventId)}/artifact`,
    );
  }

  // ---- code packages ----

  async function fetchPackages() {
    return command<CodePackage[]>("fetch_packages", {});
  }

  async function fetchPackage(packageName: string) {
    return command<PackageDetail>("fetch_package", { packageName });
  }

  // every published export, including older versions: a workflow pinned to version 2 still needs to be
  // explicable after version 3 ships.
  async function fetchPackagePreparations(packageName: string) {
    return command<PackageWorkerPreparation[]>("fetch_package_preparations", { packageName });
  }

  async function fetchPackageCatalog() {
    return command<PackageCatalogEntry[]>("fetch_package_catalog", {});
  }

  async function deletePackage(packageName: string) {
    return command<JsonRecord>("delete_package", { packageName });
  }

  async function restorePackage(packageName: string) {
    return command<JsonRecord>("restore_package", { packageName });
  }

  /// store a package archive under the digest of its bytes.
  ///
  /// the server keeps it only if it does not already hold that digest, so re-publishing unchanged
  /// code moves the bytes once and never again.
  async function uploadPackageArtifact(digest: string, bytes: ArrayBuffer) {
    // tauri's ipc is json, so the desktop build hands the archive over base64-encoded and the rust
    // side decodes it; the web build posts the bytes themselves.
    return command<PackageArtifact>(
      "upload_package_artifact",
      isTauriRuntime() ? { digest, base64: base64Encode(bytes) } : { digest, bytes },
    );
  }

  async function downloadPackageArtifact(digest: string): Promise<ArrayBuffer> {
    if (isTauriRuntime()) {
      const bytes = await command<number[]>("download_package_artifact", { digest });
      return new Uint8Array(bytes).buffer;
    }

    return command<ArrayBuffer>("download_package_artifact", { digest });
  }

  function base64Encode(bytes: ArrayBuffer): string {
    // chunked so a multi-megabyte archive does not blow the argument limit of `String.fromCharCode`.
    const view = new Uint8Array(bytes);
    const chunks: string[] = [];

    for (let at = 0; at < view.length; at += 0x8000) {
      chunks.push(String.fromCharCode(...view.subarray(at, at + 0x8000)));
    }

    return btoa(chunks.join(""));
  }

  async function regeneratePackageSchema(request: {
    manifest: PackageManifest;
    sources: Record<string, string>;
  }) {
    return command<{ manifest: PackageManifest; sdk_sources: Record<string, string> }>(
      "regenerate_package_schema",
      { request },
    );
  }

  /// publish one version of a package against an artifact already stored.
  async function publishPackageVersion(request: NewPackageVersion) {
    return command<PackageVersion>("publish_package_version", { request });
  }

  // point an alias at a version, by number or at whatever another alias currently names.
  async function setPackageAlias(
    packageName: string,
    alias: string,
    version?: number,
    fromAlias?: string,
  ) {
    return command<JsonRecord>("set_package_alias", {
      packageName,
      alias,
      version: version ?? null,
      fromAlias: fromAlias ?? null,
    });
  }

  async function deletePackageAlias(packageName: string, alias: string) {
    return command<JsonRecord>("delete_package_alias", { packageName, alias });
  }

  async function invokePackage(
    packageName: string,
    exportName: string,
    input: JsonRecord,
    // an alias resolves at call time and a version pins; passing neither takes whatever the package's
    // default alias currently names.
    selector: { alias?: string | null; version?: number | null } = {},
  ) {
    if (selector.alias != null && selector.version != null) {
      throw new Error("Select a package alias or version, never both");
    }

    return command<JsonRecord>("invoke_package", {
      packageName,
      exportName,
      input,
      alias: selector.alias ?? null,
      version: selector.version ?? null,
    });
  }

  // ---- the rexrap console ----

  async function fetchConsoleSessions() {
    return command<ConsoleSession[]>("list_console_sessions", {});
  }

  async function createConsoleSession(name?: string) {
    return command<ConsoleSession>("create_console_session", { name: name ?? null });
  }

  async function fetchConsoleSession(sessionId: string) {
    return command<ConsoleSessionDetail>("fetch_console_session", { sessionId });
  }

  async function renameConsoleSession(sessionId: string, name: string) {
    return command<ConsoleSessionDetail>("rename_console_session", { sessionId, name });
  }

  async function deleteConsoleSession(sessionId: string) {
    return command<JsonRecord>("delete_console_session", { sessionId });
  }

  async function clearConsoleSession(sessionId: string) {
    return command<JsonRecord>("clear_console_session", { sessionId });
  }

  async function createConsoleCell(sessionId: string, source: string, label?: string | null) {
    return command<ConsoleCell>("create_console_cell", {
      sessionId,
      source,
      label: label ?? null,
      position: null,
    });
  }

  // Re-read a cell to follow a scratch run. The backend settles the cell from
  // the run before answering, so a poll never shows `running` forever.
  async function fetchConsoleCell(cellId: string) {
    return command<ConsoleCell>("fetch_console_cell", { cellId });
  }

  async function updateConsoleCell(cellId: string, source: string, label?: string | null) {
    return command<ConsoleCell>("update_console_cell", {
      cellId,
      source,
      label: label ?? null,
      position: null,
    });
  }

  async function deleteConsoleCell(cellId: string) {
    return command<JsonRecord>("delete_console_cell", { cellId });
  }

  async function runConsoleCell(cellId: string) {
    return command<ConsoleCell>("run_console_cell", { cellId });
  }

  async function cancelConsoleCell(cellId: string) {
    return command<JsonRecord>("cancel_console_cell", { cellId });
  }

  async function replayConsoleCell(cellId: string) {
    return command<ConsoleCell>("replay_console_cell", { cellId });
  }

  function fetchDurableWorkspaces(offset = 0) {
    return command<import("../domain/models/workspaces").DurableWorkspace[]>(
      "list_durable_workspaces",
      { offset },
    );
  }

  function fetchWorkspaceVersions(workspaceId: string, offset = 0) {
    return command<import("../domain/models/workspaces").WorkspaceSnapshot[]>(
      "workspace_versions",
      {
        workspaceId,
        offset,
      },
    );
  }

  function fetchWorkspaceDiff(
    workspaceId: string,
    before: number,
    after: number,
    cursor: string | null = null,
  ) {
    return command<import("../domain/models/workspaces").WorkspaceDiff>("workspace_diff", {
      workspaceId,
      before,
      after,
      cursor,
    });
  }

  function fetchWorkspaceDirectory(
    workspaceId: string,
    version: number,
    path = "",
    cursor: string | null = null,
    results = false,
  ) {
    return command<import("../domain/models/workspaces").WorkspaceDirectory>(
      "workspace_directory",
      {
        workspaceId,
        version,
        path,
        cursor,
        results,
      },
    );
  }

  function decodeWorkspacePreview(bytes: Uint8Array): string {
    let text: string;

    try {
      text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);

      if (text.includes("\0")) {
        return "Binary content. Download the file to inspect it.";
      }
    } catch {
      return "Binary or non-UTF-8 content. Download the file to inspect it.";
    }

    return bytes.length === 1048576
      ? "Preview limited to the first 1 MiB; download for the complete content.\n\n" + text
      : text || "(empty file)";
  }

  async function previewWorkspaceFile(
    workspaceId: string,
    version: number,
    path: string,
    result = false,
  ) {
    if (isTauriRuntime()) {
      const bytes = await command<number[]>("workspace_preview", {
        workspaceId,
        version,
        path,
        result,
      });
      return decodeWorkspacePreview(new Uint8Array(bytes));
    }

    const query = result
      ? `name=${encodeURIComponent(path)}&preview=true`
      : `path=${encodeURIComponent(path)}&length=1048576`;
    const blob = await downloadBinary(
      `workspaces/${encodeURIComponent(workspaceId)}/versions/${String(version)}/${result ? "result" : "content"}?${query}`,
    );
    return decodeWorkspacePreview(new Uint8Array(await blob.arrayBuffer()));
  }

  function deleteDurableWorkspace(workspaceId: string, version: number | null = null) {
    return command<null>("delete_durable_workspace", { workspaceId, version });
  }

  async function downloadWorkspaceVersion(
    workspaceId: string,
    version: number,
    path: string | null = null,
    result = false,
    transferId: string | null = null,
  ): Promise<string | null> {
    if (isTauriRuntime()) {
      await command<null>("download_workspace_version", {
        workspaceId,
        version,
        path,
        result,
        transferId,
      });
      return null;
    }

    const ticket = await fetchIngressJson<{ id: string }>(
      `workspaces/${encodeURIComponent(workspaceId)}/versions/${String(version)}/downloads`,
      { method: "POST", body: JSON.stringify({ path, result, transfer_id: transferId }) },
    );
    return `${apiBaseUrl()}/workspace-downloads/${encodeURIComponent(ticket.id)}`;
  }

  function fetchAdapterDeliveries(adapterId: string) {
    return fetchIngressJson<
      import("../domain/models/orchestration/orchestration").AdapterDeliveryRecord[]
    >(`orchestrations/adapters/${encodeURIComponent(adapterId)}/deliveries`);
  }

  function fetchAdapterAttempts(adapterId: string) {
    return fetchIngressJson<
      import("../domain/models/orchestration/orchestration").AdapterPollAttempt[]
    >(`orchestrations/adapters/${encodeURIComponent(adapterId)}/attempts`);
  }

  function fetchAdapterInspection(adapterId: string) {
    return fetchIngressJson<{ mode: "disabled" | "paused" | "review" }>(
      `orchestrations/adapters/${encodeURIComponent(adapterId)}/inspection`,
    );
  }

  function setAdapterInspection(adapterId: string, mode: "disabled" | "paused" | "review") {
    return fetchIngressJson(`orchestrations/adapters/${encodeURIComponent(adapterId)}/inspection`, {
      method: "PUT",
      body: JSON.stringify({ mode }),
    });
  }

  function decideAdapterDelivery(
    adapterId: string,
    deliveryId: string,
    decision: "approve" | "retry" | "drop",
  ) {
    return fetchIngressJson(
      `orchestrations/adapters/${encodeURIComponent(adapterId)}/deliveries/${encodeURIComponent(deliveryId)}/${decision}`,
      { method: "POST" },
    );
  }

  function releasePausedAdapterDeliveries(adapterId: string) {
    return fetchIngressJson<{ released: number; remaining: number }>(
      `orchestrations/adapters/${encodeURIComponent(adapterId)}/deliveries/release`,
      { method: "POST" },
    );
  }

  function fetchOrchestrationDebugControl(pipelineId: string) {
    return fetchIngressJson<{ paused: boolean; steps: number }>(
      `pipelines/${encodeURIComponent(pipelineId)}/orchestration-debug`,
    );
  }

  function setOrchestrationDebugControl(pipelineId: string, paused: boolean, steps = 0) {
    return fetchIngressJson(`pipelines/${encodeURIComponent(pipelineId)}/orchestration-debug`, {
      method: "PUT",
      body: JSON.stringify({ paused, steps }),
    });
  }

  function createWorkspaceTransfer(
    workspaceId: string,
    version: number,
    importing = false,
    filesystem = false,
  ) {
    return command<import("../domain/models/workspaces").WorkspaceTransfer>(
      "create_workspace_transfer",
      { workspaceId, version, importing, filesystem },
    );
  }

  function fetchWorkspaceTransfer(id: string) {
    return command<import("../domain/models/workspaces").WorkspaceTransfer>("workspace_transfer", {
      id,
    });
  }

  function cancelWorkspaceTransfer(id: string) {
    return command<null>("cancel_workspace_transfer", { id });
  }

  async function importWorkspaceArchive(key: string, file: File | null = null) {
    if (isTauriRuntime()) {
      return command<import("../domain/models/workspaces").WorkspaceTransfer | null>(
        "import_workspace_archive",
        { key },
      );
    }

    if (!file) {
      throw new Error("Choose an OCI layout tar archive");
    }

    const workspace = await fetchIngressJson<{ id: string }>("workspaces", {
      method: "POST",
      body: JSON.stringify({ key }),
    });
    const job = await createWorkspaceTransfer(workspace.id, 0, true);
    const token = httpAuthToken();
    const response = await fetch(
      `${apiBaseUrl()}/workspace-transfers/${encodeURIComponent(job.id)}/content`,
      {
        method: "PUT",
        body: file,
        headers: token ? { authorization: `Bearer ${token}` } : undefined,
      },
    );

    if (!response.ok) {
      throw new Error(`Workspace upload failed (${String(response.status)})`);
    }

    return response.json() as Promise<import("../domain/models/workspaces").WorkspaceTransfer>;
  }

  function fetchWorkspaceSnapshot(workspaceId: string, version: number) {
    return command<import("../domain/models/workspaces").WorkspaceSnapshot>("workspace_snapshot", {
      workspaceId,
      version,
    });
  }

  function createDurableWorkspace(key: string) {
    return command<import("../domain/models/workspaces").DurableWorkspace>(
      "create_durable_workspace",
      { key },
    );
  }

  return {
    fetchIngressAdmission,
    fetchIngressTimeline,
    listExternalIngressControl,
    configureExternalIngressGate,
    approveExternalIngress,
    dropExternalIngress,
    releaseExternalIngress,
    listBrokerIngressControl,
    fetchBrokerIngressSession,
    configureBrokerIngressSession,
    renewBrokerIngressSession,
    approveBrokerIngress,
    dropBrokerIngress,
    fetchSystemProfile,
    fetchLicenseStatus,
    fetchLicenseInstallation,
    installLicense,
    transitionOperatingProfile,
    preflightOperatingProfile,
    cancelProfileTransition,
    fetchAuthConfig,
    fetchAuthMe,
    updateCurrentUser,
    changeCurrentPassword,
    listCurrentSessions,
    revokeCurrentSession,
    revokeOtherSessions,
    listPersonalApiKeys,
    listPersonalApiKeyScopes,
    createPersonalApiKey,
    login,
    refreshSession,
    logout,
    fetchAuthSettings,
    saveAuthSettings,
    fetchServerSettings,
    saveServerSettings,
    setAccessToken,
    listResourceGrants,
    createResourceGrant,
    revokeResourceGrant,
    transferResourceOwner,
    fetchResourceOwner,
    listUsers,
    createUser,
    updateUser,
    deleteUser,
    listTeams,
    createTeam,
    updateTeam,
    deleteTeam,
    listTeamMembers,
    listUserTeams,
    addTeamMember,
    removeTeamMember,
    listApiKeys,
    createApiKey,
    updateApiKey,
    revokeApiKey,
    listDeadLetters,
    listBrokerMessages,
    listAuditLog,
    rotateApiKey,
    grantResourceAccess,
    getServiceStatus,
    startServiceDiscovery,
    fetchWorkflowRunEffectArtifacts,
    fetchWorkflowContinuations,
    fetchWorkflowEffects,
    fetchWorkflowEffectOutput,
    settleWorkflowEffect,
    fetchWorkflowJournal,
    fetchWorkflowVmCursors,
    fetchWorkflowRunTransitions,
    fetchWorkflowNodeTransitions,
    fetchWorkflows,
    saveWorkflow,
    saveWorkflowBundle,
    simulateWorkflow,
    saveWorkflowRexRap,
    compileRexRap,
    analyzeRexRap,
    completeRexRap,
    hoverRexRap,
    formatRexRap,
    decompileToRexRap,
    renderRexRapProgram,
    evaluateExpression,
    inspectDevPack,
    readDevPackFile,
    writeDevPackFile,
    applyDevPack,
    deleteWorkflow,
    duplicateWorkflow,
    fetchWorkflowRevisions,
    fetchWorkflowRevision,
    restoreWorkflowRevision,
    fetchWorkflowTriggers,
    saveWorkflowTrigger,
    deleteWorkflowTrigger,
    fetchDueTriggers,
    createTriggerRun,
    exportWorkflowBundle,
    fetchPipelines,
    fetchPipeline,
    savePipeline,
    fetchPipelineRexRap,
    savePipelineRexRap,
    deletePipeline,
    setPipelineOwner,
    fetchPipelineTriggers,
    savePipelineTrigger,
    deletePipelineTrigger,
    createPipelineRun,
    admitPipelineIngress,
    fetchPipelineRuns,
    fetchOrchestrations,
    fetchOrchestration,
    fetchOrchestrationEpochs,
    fetchOrchestrationEvents,
    fetchOrchestrationEvidence,
    fetchOrchestrationCommands,
    fetchOrchestrationWorkspaces,
    fetchOrchestrationAliases,
    addOrchestrationAlias,
    deleteOrchestrationAlias,
    fetchExternalOperations,
    resolveExternalOperation,
    fetchAdapterKinds,
    fetchAdapters,
    fetchAdapterSummaries,
    fetchAdapter,
    fetchAdapterRevisions,
    fetchAdapterPollStatus,
    applyAdapter,
    validateAdapterDraft,
    testAdapterDraft,
    setAdapterEnabled,
    deleteAdapter,
    testAdapter,
    fetchAdapterHealth,
    reloadAdapterHost,
    sendOrchestrationIntent,
    requeueOrchestration,
    fetchPipelineRun,
    deletePipelineRun,
    cancelPipelineRun,
    pausePipelineRun,
    resumePipelineRun,
    retryPipelineMember,
    resolvePipelineRun,
    createWorkflowRun,
    fetchWorkflowRuns,
    fetchWorkflowRun,
    deleteWorkflowRun,
    stepWorkflowRun,
    continueWorkflowRun,
    setWorkflowRunBreakpoints,
    runWorkflowToNode,
    setWorkflowRunPauseOnFailure,
    cancelWorkflowRun,
    controlWorkflowEffectTerminal,
    steerMission,
    pauseWorkflowRun,
    resumeWorkflowRun,
    replayWorkflowRun,
    fetchReplayPlan,
    fetchWorkflowContractImpact,
    renameWorkflowRun,
    fetchNotifications,
    markNotificationRead,
    markAllNotificationsRead,
    deleteNotification,
    applyNotificationAction,
    fetchNotificationDeliveries,
    fetchNotificationPolicies,
    createNotificationPolicy,
    updateNotificationPolicy,
    deleteNotificationPolicy,
    fetchFreezeWindows,
    createFreezeWindow,
    updateFreezeWindow,
    deleteFreezeWindow,
    backfillWorkflowTrigger,
    createCalendarSubscription,
    deleteCalendarSubscription,
    calendarSubscriptionUrl,
    downloadScheduleCalendar,
    deleteArtifact,
    deleteGate,
    deleteAutomationEvent,
    fetchReplicaSamples,
    fetchReplicaProviders,
    setWorkflowOwner,
    fetchSupervisorStatus,
    fetchResourceRecords,
    fetchProviders,
    fetchRexRapPackageVersions,
    fetchNodeKinds,
    fetchTriggerKinds,
    fetchEnumCatalogs,
    fetchReplicas,
    createAgentDirective,
    listAgentDirectives,
    createAgentEnrollmentToken,
    listAgentEnrollmentTokens,
    revokeAgentEnrollmentToken,
    listAgentMachines,
    invalidateAgentMachine,
    kickReplica,
    fetchNodeBackends,
    fetchNodes,
    scaleNodes,
    stopNode,
    listMyOrgs,
    listOrgs,
    createOrg,
    updateOrg,
    deleteOrg,
    switchOrg,
    switchPlatform,
    listOrgMembers,
    addOrgMember,
    updateOrgMember,
    removeOrgMember,
    fetchRateCard,
    updateAiRateCard,
    fetchRunAiUsage,
    fetchWorkflowAiUsage,
    fetchOrgNodes,
    scaleOrgNodes,
    fetchOrgQuota,
    fetchOrgUsage,
    fetchCredentials,
    fetchCredential,
    saveCredential,
    moveCredential,
    deleteCredential,
    fetchForeignLanguageRuntime,
    saveForeignLanguageRuntime,
    fetchApprovals,
    approveApproval,
    rejectApproval,
    fetchGates,
    openGate,
    closeGate,
    deliverSignal,
    requestRunInterrupt,
    fetchStarterPacks,
    installStarterPack,
    importPackArchive,
    fetchWorkflowFiles,
    fetchExecutionProfiles,
    fetchExecutionProfileCollectionStatuses,
    putExecutionProfile,
    deleteExecutionProfile,
    rotateExecutionProfile,
    testExecutionProfile,
    uploadWorkflowFile,
    archiveWorkflowFile,
    downloadWorkflowFileContent,
    downloadWorkflowEffectArtifact,
    fetchPackages,
    fetchPackage,
    fetchPackageCatalog,
    fetchPackagePreparations,
    deletePackage,
    restorePackage,
    uploadPackageArtifact,
    downloadPackageArtifact,
    regeneratePackageSchema,
    publishPackageVersion,
    setPackageAlias,
    deletePackageAlias,
    invokePackage,
    fetchConsoleSessions,
    createConsoleSession,
    fetchConsoleSession,
    renameConsoleSession,
    deleteConsoleSession,
    clearConsoleSession,
    createConsoleCell,
    fetchConsoleCell,
    updateConsoleCell,
    deleteConsoleCell,
    runConsoleCell,
    cancelConsoleCell,
    replayConsoleCell,
    fetchDurableWorkspaces,
    fetchWorkspaceVersions,
    fetchWorkspaceDiff,
    fetchWorkspaceDirectory,
    previewWorkspaceFile,
    deleteDurableWorkspace,
    downloadWorkspaceVersion,
    fetchAdapterDeliveries,
    fetchAdapterAttempts,
    fetchAdapterInspection,
    setAdapterInspection,
    decideAdapterDelivery,
    releasePausedAdapterDeliveries,
    fetchOrchestrationDebugControl,
    setOrchestrationDebugControl,
    createWorkspaceTransfer,
    fetchWorkspaceTransfer,
    cancelWorkspaceTransfer,
    importWorkspaceArchive,
    fetchWorkspaceSnapshot,
    createDurableWorkspace,
    setUnauthorizedHandler,
  };
}

export const defaultCommandCenterApi = createCommandCenterApi({
  session: defaultCommandSession,
  http: defaultHttpRuntime,
});
export const {
  fetchIngressAdmission,
  fetchIngressTimeline,
  listExternalIngressControl,
  configureExternalIngressGate,
  approveExternalIngress,
  dropExternalIngress,
  releaseExternalIngress,
  listBrokerIngressControl,
  fetchBrokerIngressSession,
  configureBrokerIngressSession,
  renewBrokerIngressSession,
  approveBrokerIngress,
  dropBrokerIngress,
  fetchSystemProfile,
  fetchLicenseStatus,
  fetchLicenseInstallation,
  installLicense,
  transitionOperatingProfile,
  preflightOperatingProfile,
  cancelProfileTransition,
  fetchAuthConfig,
  fetchAuthMe,
  updateCurrentUser,
  changeCurrentPassword,
  listCurrentSessions,
  revokeCurrentSession,
  revokeOtherSessions,
  listPersonalApiKeys,
  listPersonalApiKeyScopes,
  createPersonalApiKey,
  login,
  refreshSession,
  logout,
  fetchAuthSettings,
  saveAuthSettings,
  fetchServerSettings,
  saveServerSettings,
  setAccessToken,
  listResourceGrants,
  createResourceGrant,
  revokeResourceGrant,
  transferResourceOwner,
  fetchResourceOwner,
  listUsers,
  createUser,
  updateUser,
  deleteUser,
  listTeams,
  createTeam,
  updateTeam,
  deleteTeam,
  listTeamMembers,
  listUserTeams,
  addTeamMember,
  removeTeamMember,
  listApiKeys,
  createApiKey,
  updateApiKey,
  revokeApiKey,
  listDeadLetters,
  listBrokerMessages,
  listAuditLog,
  rotateApiKey,
  grantResourceAccess,
  getServiceStatus,
  startServiceDiscovery,
  fetchWorkflowRunEffectArtifacts,
  fetchWorkflowContinuations,
  fetchWorkflowEffects,
  fetchWorkflowEffectOutput,
  settleWorkflowEffect,
  fetchWorkflowJournal,
  fetchWorkflowVmCursors,
  fetchWorkflowRunTransitions,
  fetchWorkflowNodeTransitions,
  fetchWorkflows,
  saveWorkflow,
  saveWorkflowBundle,
  simulateWorkflow,
  saveWorkflowRexRap,
  compileRexRap,
  analyzeRexRap,
  completeRexRap,
  hoverRexRap,
  formatRexRap,
  decompileToRexRap,
  renderRexRapProgram,
  evaluateExpression,
  inspectDevPack,
  readDevPackFile,
  writeDevPackFile,
  applyDevPack,
  deleteWorkflow,
  duplicateWorkflow,
  fetchWorkflowRevisions,
  fetchWorkflowRevision,
  restoreWorkflowRevision,
  fetchWorkflowTriggers,
  saveWorkflowTrigger,
  deleteWorkflowTrigger,
  fetchDueTriggers,
  createTriggerRun,
  exportWorkflowBundle,
  fetchPipelines,
  fetchPipeline,
  savePipeline,
  fetchPipelineRexRap,
  savePipelineRexRap,
  deletePipeline,
  setPipelineOwner,
  fetchPipelineTriggers,
  savePipelineTrigger,
  deletePipelineTrigger,
  createPipelineRun,
  admitPipelineIngress,
  fetchPipelineRuns,
  fetchOrchestrations,
  fetchOrchestration,
  fetchOrchestrationEpochs,
  fetchOrchestrationEvents,
  fetchOrchestrationEvidence,
  fetchOrchestrationCommands,
  fetchOrchestrationWorkspaces,
  fetchOrchestrationAliases,
  addOrchestrationAlias,
  deleteOrchestrationAlias,
  fetchExternalOperations,
  resolveExternalOperation,
  fetchAdapterKinds,
  fetchAdapters,
  fetchAdapterSummaries,
  fetchAdapter,
  fetchAdapterRevisions,
  fetchAdapterPollStatus,
  applyAdapter,
  validateAdapterDraft,
  testAdapterDraft,
  setAdapterEnabled,
  deleteAdapter,
  testAdapter,
  fetchAdapterHealth,
  reloadAdapterHost,
  sendOrchestrationIntent,
  requeueOrchestration,
  fetchPipelineRun,
  deletePipelineRun,
  cancelPipelineRun,
  pausePipelineRun,
  resumePipelineRun,
  retryPipelineMember,
  resolvePipelineRun,
  createWorkflowRun,
  fetchWorkflowRuns,
  fetchWorkflowRun,
  deleteWorkflowRun,
  stepWorkflowRun,
  continueWorkflowRun,
  setWorkflowRunBreakpoints,
  runWorkflowToNode,
  setWorkflowRunPauseOnFailure,
  cancelWorkflowRun,
  controlWorkflowEffectTerminal,
  steerMission,
  pauseWorkflowRun,
  resumeWorkflowRun,
  replayWorkflowRun,
  fetchReplayPlan,
  fetchWorkflowContractImpact,
  renameWorkflowRun,
  fetchNotifications,
  markNotificationRead,
  markAllNotificationsRead,
  deleteNotification,
  applyNotificationAction,
  fetchNotificationDeliveries,
  fetchNotificationPolicies,
  createNotificationPolicy,
  updateNotificationPolicy,
  deleteNotificationPolicy,
  fetchFreezeWindows,
  createFreezeWindow,
  updateFreezeWindow,
  deleteFreezeWindow,
  backfillWorkflowTrigger,
  createCalendarSubscription,
  deleteCalendarSubscription,
  calendarSubscriptionUrl,
  downloadScheduleCalendar,
  deleteArtifact,
  deleteGate,
  deleteAutomationEvent,
  fetchReplicaSamples,
  fetchReplicaProviders,
  setWorkflowOwner,
  fetchSupervisorStatus,
  fetchResourceRecords,
  fetchProviders,
  fetchRexRapPackageVersions,
  fetchNodeKinds,
  fetchTriggerKinds,
  fetchEnumCatalogs,
  fetchReplicas,
  createAgentDirective,
  listAgentDirectives,
  createAgentEnrollmentToken,
  listAgentEnrollmentTokens,
  revokeAgentEnrollmentToken,
  listAgentMachines,
  invalidateAgentMachine,
  kickReplica,
  fetchNodeBackends,
  fetchNodes,
  scaleNodes,
  stopNode,
  listMyOrgs,
  listOrgs,
  createOrg,
  updateOrg,
  deleteOrg,
  switchOrg,
  switchPlatform,
  listOrgMembers,
  addOrgMember,
  updateOrgMember,
  removeOrgMember,
  fetchRateCard,
  updateAiRateCard,
  fetchRunAiUsage,
  fetchWorkflowAiUsage,
  fetchOrgNodes,
  scaleOrgNodes,
  fetchOrgQuota,
  fetchOrgUsage,
  fetchCredentials,
  fetchCredential,
  saveCredential,
  moveCredential,
  deleteCredential,
  fetchForeignLanguageRuntime,
  saveForeignLanguageRuntime,
  fetchApprovals,
  approveApproval,
  rejectApproval,
  fetchGates,
  openGate,
  closeGate,
  deliverSignal,
  requestRunInterrupt,
  fetchStarterPacks,
  installStarterPack,
  importPackArchive,
  fetchWorkflowFiles,
  fetchExecutionProfiles,
  fetchExecutionProfileCollectionStatuses,
  putExecutionProfile,
  deleteExecutionProfile,
  rotateExecutionProfile,
  testExecutionProfile,
  uploadWorkflowFile,
  archiveWorkflowFile,
  downloadWorkflowFileContent,
  downloadWorkflowEffectArtifact,
  fetchPackages,
  fetchPackage,
  fetchPackageCatalog,
  fetchPackagePreparations,
  deletePackage,
  restorePackage,
  uploadPackageArtifact,
  downloadPackageArtifact,
  regeneratePackageSchema,
  publishPackageVersion,
  setPackageAlias,
  deletePackageAlias,
  invokePackage,
  fetchConsoleSessions,
  createConsoleSession,
  fetchConsoleSession,
  renameConsoleSession,
  deleteConsoleSession,
  clearConsoleSession,
  createConsoleCell,
  fetchConsoleCell,
  updateConsoleCell,
  deleteConsoleCell,
  runConsoleCell,
  cancelConsoleCell,
  replayConsoleCell,
  fetchDurableWorkspaces,
  fetchWorkspaceVersions,
  fetchWorkspaceDiff,
  fetchWorkspaceDirectory,
  previewWorkspaceFile,
  deleteDurableWorkspace,
  downloadWorkspaceVersion,
  fetchAdapterDeliveries,
  fetchAdapterAttempts,
  fetchAdapterInspection,
  setAdapterInspection,
  decideAdapterDelivery,
  releasePausedAdapterDeliveries,
  fetchOrchestrationDebugControl,
  setOrchestrationDebugControl,
  createWorkspaceTransfer,
  fetchWorkspaceTransfer,
  cancelWorkspaceTransfer,
  importWorkspaceArchive,
  fetchWorkspaceSnapshot,
  createDurableWorkspace,
} = defaultCommandCenterApi;
export type CommandCenterApi = ReturnType<typeof createCommandCenterApi>;

export const setUnauthorizedHandler = defaultCommandCenterApi.setUnauthorizedHandler;
