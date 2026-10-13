<template>
  <LoginView v-if="auth.required && !auth.authenticated" />
  <AppShell v-else>
    <ProfileSecurityView v-if="app.activeTab === 'Profile'" />
    <DevView v-if="app.activeTab === 'Dev' && isDesktop" />
    <section v-else-if="app.activeTab === 'Dev'" class="pane">
      <div class="py-3.5 text-fg-muted">
        The Dev environment is only available in the desktop client. It is disabled in the hosted
        web app.
      </div>
    </section>
    <PipelinesView v-if="app.activeTab === 'Pipelines'" />
    <PipelineRunsView v-if="app.activeTab === 'PipelineRuns'" />
    <OrchestrationsView v-if="app.activeTab === 'Orchestrations'" />
    <MissionsView v-if="app.activeTab === 'Missions'" />
    <WorkflowsView v-show="app.activeTab === 'Workflows'" />
    <RunsView v-show="app.activeTab === 'Runs'" />
    <ExecutionProfilesView v-if="app.activeTab === 'ExecutionProfiles'" />
    <ReplicasView v-if="app.activeTab === 'Replicas'" />
    <ApprovalsView v-if="app.activeTab === 'Approvals'" />
    <NotificationsView v-if="app.activeTab === 'Notifications'" />
    <EventsView v-if="app.activeTab === 'Events'" />
    <ExternalItemsView v-if="app.activeTab === 'ExternalItems'" />
    <PackagesView v-if="app.activeTab === 'Packages'" />
    <WorkspacesView v-if="app.activeTab === 'Workspaces'" />
    <FilesView v-if="app.activeTab === 'Files'" />
    <ConsoleView v-if="app.activeTab === 'Console'" />
    <GatesView v-if="app.activeTab === 'Gates'" />
    <SchedulesView v-if="app.activeTab === 'Schedules'" />
    <SecretsView v-if="app.activeTab === 'Configs'" setting-kind="config" />
    <SecretsView v-if="app.activeTab === 'Secrets'" setting-kind="secret" />
    <OrganizationView v-if="app.activeTab === 'Organization'" />
    <OrgResourcesView v-if="app.activeTab === 'OrgResources'" />
    <AdminSettingsView v-if="app.activeTab === 'AdminSettings'" />
    <PermissionsView v-if="app.activeTab === 'Permissions'" />
    <IngressControlView v-if="app.activeTab === 'IngressControl'" />
    <ControlCoverageView v-if="app.activeTab === 'ControlCoverage'" />
    <AuditLogView v-if="app.activeTab === 'AuditLog'" />
  </AppShell>
  <ReplayPlanDialog v-if="replayPlan" :plan="replayPlan" @complete="completeReplayReview" />
</template>

<script setup lang="ts">
import { defineAsyncComponent, onBeforeUnmount, onMounted, watch, shallowRef } from "vue";
import ReplayPlanDialog from "./ui/components/workflow/ReplayPlanDialog.vue";
import { setReplayPlanReviewer } from "./core/api/replayReview";
import type { ReplayPlan } from "./core/domain/models/workflow/replay";
import { getPlatformAdapter } from "./core/platform";
import { pingBackendHealth } from "./core/api/httpRuntime";
import AppShell from "./ui/components/shell/AppShell.vue";
import { useBreakpoint } from "./ui/composables/useBreakpoint";
import { useEventStream } from "./ui/composables/useEventStream";
import { useUrlSync } from "./ui/composables/useUrlSync";
import { endpointForTab, isResourceTab, useAppStore } from "./ui/adapters/pinia/app";
import { useAuthStore } from "./ui/adapters/pinia/auth";
import LoginView from "./ui/views/LoginView.vue";
import { useNotificationsStore } from "./ui/adapters/pinia/notifications";
import { useResourcesStore } from "./ui/adapters/pinia/resources";
import { useOrgsStore } from "./ui/adapters/pinia/orgs";
import { useSecretsStore } from "./ui/adapters/pinia/secrets";
import { useWorkflowsStore } from "./ui/adapters/pinia/workflows";
import { useProvidersStore } from "./ui/adapters/pinia/providers";
import { useCatalogMetadataStore } from "./ui/adapters/pinia/catalogMetadata";
import { usePermissionsStore } from "./ui/adapters/pinia/permissions";
import { useAdminSettingsStore } from "./ui/adapters/pinia/adminSettings";
import { useDisplayPreferencesStore } from "./ui/adapters/pinia/displayPreferences";
import { useConsoleStore } from "./ui/adapters/pinia/console";
import { useWorkspacesStore } from "./ui/adapters/pinia/workspaces";
import { usePackagesStore } from "./ui/adapters/pinia/packages";
import { useGatesStore } from "./ui/adapters/pinia/gates";
import { useExecutionProfilesStore } from "./ui/adapters/pinia/executionProfiles";
import { useResizableTables } from "./ui/composables/useResizableTables";

const RunsView = defineAsyncComponent(() => import("./ui/views/RunsView.vue"));
const replayPlan = shallowRef<ReplayPlan | null>(null);
let replayResolve: ((accepted: boolean) => void) | undefined;
setReplayPlanReviewer(
  (plan) =>
    new Promise<boolean>((resolve) => {
      replayPlan.value = plan;
      replayResolve = resolve;
    }),
);

function completeReplayReview(accepted: boolean) {
  replayPlan.value = null;
  replayResolve?.(accepted);
  replayResolve = undefined;
}

onBeforeUnmount(() => {
  completeReplayReview(false);
  setReplayPlanReviewer(undefined);
});
const ProfileSecurityView = defineAsyncComponent(
  () => import("./ui/views/ProfileSecurityView.vue"),
);
const ExecutionProfilesView = defineAsyncComponent(
  () => import("./ui/views/ExecutionProfilesView.vue"),
);
const ReplicasView = defineAsyncComponent(() => import("./ui/views/ReplicasView.vue"));
const DevView = defineAsyncComponent(() => import("./ui/views/DevView.vue"));
const WorkflowsView = defineAsyncComponent(() => import("./ui/views/WorkflowsView.vue"));
const PipelinesView = defineAsyncComponent(() => import("./ui/views/PipelinesView.vue"));
const PipelineRunsView = defineAsyncComponent(() => import("./ui/views/PipelineRunsView.vue"));
const OrchestrationsView = defineAsyncComponent(() => import("./ui/views/OrchestrationsView.vue"));
const MissionsView = defineAsyncComponent(() => import("./ui/views/MissionsView.vue"));
const ApprovalsView = defineAsyncComponent(() => import("./ui/views/ApprovalsView.vue"));
const NotificationsView = defineAsyncComponent(() => import("./ui/views/NotificationsView.vue"));
const SchedulesView = defineAsyncComponent(() => import("./ui/views/SchedulesView.vue"));
const EventsView = defineAsyncComponent(() => import("./ui/views/EventsView.vue"));
const ExternalItemsView = defineAsyncComponent(() => import("./ui/views/ExternalItemsView.vue"));
const WorkspacesView = defineAsyncComponent(() => import("./ui/views/WorkspacesView.vue"));
const PackagesView = defineAsyncComponent(() => import("./ui/views/PackagesView.vue"));
const FilesView = defineAsyncComponent(() => import("./ui/views/FilesView.vue"));
const ConsoleView = defineAsyncComponent(() => import("./ui/views/ConsoleView.vue"));
const GatesView = defineAsyncComponent(() => import("./ui/views/GatesView.vue"));
const SecretsView = defineAsyncComponent(() => import("./ui/views/SecretsView.vue"));
const PermissionsView = defineAsyncComponent(() => import("./ui/views/PermissionsView.vue"));
const OrganizationView = defineAsyncComponent(() => import("./ui/views/OrganizationView.vue"));
const OrgResourcesView = defineAsyncComponent(() => import("./ui/views/OrgResourcesView.vue"));
const AdminSettingsView = defineAsyncComponent(() => import("./ui/views/AdminSettingsView.vue"));
const IngressControlView = defineAsyncComponent(() => import("./ui/views/IngressControlView.vue"));
const ControlCoverageView = defineAsyncComponent(
  () => import("./ui/views/ControlCoverageView.vue"),
);
const AuditLogView = defineAsyncComponent(() => import("./ui/views/AuditLogView.vue"));

const app = useAppStore();
const auth = useAuthStore();
const platform = getPlatformAdapter();
const discovery = platform.serviceDiscovery;
const isDesktop = discovery.isDesktop();
const workflows = useWorkflowsStore();
const resources = useResourcesStore();
const orgs = useOrgsStore();
const notifications = useNotificationsStore();
const secrets = useSecretsStore();
const providers = useProvidersStore();
const catalogMetadata = useCatalogMetadataStore();
const permissions = usePermissionsStore();
const adminSettings = useAdminSettingsStore();
const consoleStore = useConsoleStore();
const packages = usePackagesStore();
const workspaces = useWorkspacesStore();
const gates = useGatesStore();
const executionProfiles = useExecutionProfilesStore();
// instantiate the preference adapter for display controls; bootstrap owns DOM theme application.
useDisplayPreferencesStore();
// track viewport size and publish it as document[data-viewport] for css + layout logic.
useBreakpoint();
useEventStream();
// keep the URL hash in sync with the active tab + selected workflow/run (deep links, back/forward).
useUrlSync();
useResizableTables();

let unlistenUrl: (() => void) | undefined;
let unlistenError: (() => void) | undefined;
let replicaRefreshTimer = 0;
let healthPollTimer = 0;
let tenantRefreshId = 0;

onMounted(async () => {
  unlistenUrl = await discovery.listenServiceUrlChanged((serviceUrl) => {
    void handleServiceUrlChanged(serviceUrl);
  });
  unlistenError = await discovery.listenDiscoveryError((message) => {
    app.setError(message);
    app.initialLoading = false;
  });

  if (!discovery.isDesktop()) {
    const baseUrl = discovery.webServiceUrl();

    if (baseUrl) {
      // Publish the auth token before advertising the service URL. The event stream connects the
      // moment serviceUrl is set and presents the token in its WebSocket auth subprotocol.
      // Initializing auth first means that first connect already authenticates instead of 401ing
      // and flapping into fallback.
      await auth.init();
      app.setServiceUrl(baseUrl);

      if (auth.authenticated) {
        try {
          await refreshBackendState(true);
        } catch (err) {
          app.setError(String(err));
        }
      }
    } else {
      app.setServiceUrl(null);
      app.setError(
        "No service URL configured. Set VITE_RUNINATOR_WS_URL or serve the SPA from the runinator-command-center-web pod.",
      );
      clearBackendState();
    }

    app.initialLoading = false;

    if (baseUrl) {
      startHealthPoll();
    }

    return;
  }

  try {
    const [status] = await Promise.all([discovery.getInitialStatus(), discovery.startDiscovery()]);
    console.info("[command-center] Initial service status", status);
    app.setServiceUrl(status.service_url);

    if (!status.service_url) {
      await waitForConcreteServiceUrl();
    }

    if (app.serviceUrl) {
      await auth.init();

      if (auth.authenticated) {
        await refreshBackendState(true);
      }
    } else {
      app.setError(
        "No Runinator service discovered. Ensure the web service is running and accessible.",
      );
      clearBackendState();
    }
  } catch (err) {
    app.setError(String(err));
  } finally {
    app.initialLoading = false;
  }

  await refreshServiceStatus();
  replicaRefreshTimer = window.setInterval(() => {
    if (!app.serviceUrl) {
      return;
    }

    void refreshVisibleReplicas().catch(() => undefined);
  }, 15000);
});

// after a successful login, hydrate the backend state that was skipped while unauthenticated.
watch(
  () => auth.authenticated,
  (authenticated) => {
    if (authenticated && app.serviceUrl) {
      void refreshBackendState(true);
    } else if (!authenticated && auth.required) {
      // A failed refresh or a 401 recovery clears auth state. Remove data that was loaded under
      // the expired principal before the login screen is shown.
      clearBackendState();
    }
  },
);

watch(
  () => orgs.activeOrgId,
  (orgId, previousOrgId) => {
    if (orgId === previousOrgId || !app.serviceUrl || !auth.authenticated) {
      return;
    }

    void refreshTenantScopedState();
  },
);

watch(
  () => app.activeTab,
  (tab) => {
    // reset the shared search box so a query typed on one tab doesn't silently filter the next.
    app.searchQuery = "";

    if (tab === "Workflows" && !workflows.isDirty) {
      void workflows.refreshWorkflows();
    }

    if (tab === "Runs") {
      // data is already cached from the initial load; refresh in place without dimming.
      void workflows.fetchRecentWorkflowRuns({ background: true });
    }

    if (tab === "Replicas") {
      void refreshVisibleReplicas().catch(() => undefined);
    }

    if (tab === "Configs") {
      void secrets.refreshSecrets();
    }

    if (tab === "Secrets") {
      void secrets.refreshSecrets();
    }

    if (tab === "ExecutionProfiles") {
      void refreshVisibleExecutionProfiles();
    }

    if (tab === "AdminSettings") {
      void adminSettings.refresh();
    }

    if (tab === "Notifications") {
      void notifications.refreshNotifications();
    }

    if (tab === "Permissions") {
      void refreshVisiblePermissions();
    }

    if (!isResourceTab(tab)) {
      return;
    }

    const endpoint = endpointForTab(tab);

    if (endpoint) {
      void resources.refreshResourcesFor(endpoint);
    }
  },
);

watch(
  () => [workflows.workflows.length, resources.resourceRecords.length, secrets.secrets.length],
  () => {
    void refreshServiceStatus();
  },
);

async function refreshServiceStatus() {
  if (!discovery.isDesktop()) {
    return;
  }

  const status = await discovery.getInitialStatus().catch(() => null);

  if (!status) {
    return;
  }

  app.setServiceUrl(status.service_url);

  if (!status.service_url) {
    clearBackendState();
  }
}

async function handleServiceUrlChanged(serviceUrl: string | null) {
  const previousServiceUrl = app.serviceUrl;
  app.setServiceUrl(serviceUrl);
  app.initialLoading = false;

  if (!serviceUrl) {
    clearBackendState();
    return;
  }

  await refreshBackendState(previousServiceUrl !== serviceUrl || providers.providers.length === 0);
}

function clearBackendState() {
  workflows.clearServiceState();
  resources.clearResources();
  notifications.clearNotifications();
  secrets.clearSecrets();
  gates.clearGates();
  packages.clearPackages();
  workspaces.clear();
  executionProfiles.clear();
  consoleStore.clearConsole();
  adminSettings.clear();
  providers.clearProviders();
  permissions.clearPermissions();
  orgs.clear();
  app.clearReplicaState();
}

function clearTenantScopedState() {
  workflows.clearServiceState({ discardDraft: true });
  resources.clearResources();
  notifications.clearNotifications();
  secrets.clearSecrets();
  permissions.clearPermissions();
  gates.clearGates();
  packages.clearPackages();
  workspaces.clear();
  executionProfiles.clear();
  consoleStore.clearConsole();
  providers.clearProviders();
  app.clearReplicaState();
}

async function refreshVisibleExecutionProfiles() {
  if (!auth.capabilities.includes("execution_profiles")) {
    executionProfiles.clear();
    return;
  }

  await executionProfiles.refresh();
}

async function refreshVisibleOrganizations() {
  if (!auth.capabilities.includes("organizations")) {
    orgs.clear();
    return;
  }

  await orgs.refresh({ selectDefault: true });
}

async function refreshVisiblePermissions() {
  if (!auth.capabilities.includes("identity_management")) {
    permissions.clearPermissions();
    return;
  }

  await permissions.refreshAll();
}

async function refreshVisibleReplicas() {
  if (!auth.capabilities.includes("replica_observation")) {
    app.clearReplicaState();
    return;
  }

  await app.refreshReplicas();
}

async function refreshTenantScopedState() {
  const refreshId = ++tenantRefreshId;
  clearTenantScopedState();
  await Promise.all([
    workflows.refreshWorkflows().catch(() => undefined),
    workflows.fetchRecentWorkflowRuns().catch(() => undefined),
    resources.refreshResources().catch(() => undefined),
    notifications.refreshNotifications().catch(() => undefined),
    secrets.refreshSecrets().catch(() => undefined),
    refreshVisibleExecutionProfiles().catch(() => undefined),
    refreshVisiblePermissions().catch(() => undefined),
    gates.refreshGates().catch(() => undefined),
    providers.fetchProviders().catch(() => undefined),
    catalogMetadata.fetchCatalogs().catch(() => undefined),
    refreshVisibleReplicas().catch(() => undefined),
  ]);

  if (refreshId === tenantRefreshId) {
    app.setStatus(
      orgs.activeOrg ? `Active organization: ${orgs.activeOrg.name}` : "Active scope: Platform",
    );
  }
}

async function refreshBackendState(refreshProviders: boolean) {
  await Promise.all([
    workflows.refreshWorkflows().catch(() => undefined),
    workflows.fetchRecentWorkflowRuns().catch(() => undefined),
    resources.refreshResources().catch(() => undefined),
    notifications.refreshNotifications().catch(() => undefined),
    secrets.refreshSecrets().catch(() => undefined),
    refreshVisibleExecutionProfiles().catch(() => undefined),
    gates.refreshGates().catch(() => undefined),
    refreshVisibleReplicas().catch(() => undefined),
    // resolve the initial scope before selecting an organization for tenant users.
    refreshVisibleOrganizations().catch(() => undefined),
    refreshProviders ? providers.fetchProviders().catch(() => undefined) : Promise.resolve(),
    catalogMetadata.fetchCatalogs().catch(() => undefined),
  ]);
}

async function waitForConcreteServiceUrl(timeoutMs = 5000) {
  const startedAt = Date.now();

  while (Date.now() - startedAt < timeoutMs) {
    const status = await discovery.getInitialStatus().catch(() => null);

    if (status?.service_url) {
      app.setServiceUrl(status.service_url);
      return;
    }

    await new Promise((resolve) => window.setTimeout(resolve, 250));
  }
}

// web mode has no Tauri discovery loop, so poll the public /health endpoint to detect an idle
// outage (proxy/backend down) or recovery even when the user is not triggering requests.
function startHealthPoll() {
  if (healthPollTimer) {
    return;
  }

  healthPollTimer = window.setInterval(async () => {
    const healthy = await pingBackendHealth();

    if (healthy) {
      app.markBackendReachable();
    } else {
      app.markBackendUnreachable();
    }
  }, 10000);
}

onBeforeUnmount(() => {
  unlistenUrl?.();
  unlistenError?.();
  window.clearInterval(replicaRefreshTimer);
  window.clearInterval(healthPollTimer);
  app.dispose();
});
</script>
